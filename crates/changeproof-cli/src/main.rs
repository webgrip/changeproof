mod compose;
mod publish;
mod run;
mod served;
mod stage;
mod surfaces;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use changeproof_core::evidence::Evidence;
use changeproof_core::publish::own_words;
use changeproof_core::{guard, report};
use clap::{Parser, Subcommand};

/// Evidence for a merge request that a reviewer can watch, made from its own tests.
#[derive(Debug, Parser)]
#[command(name = "changeproof", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Write the merge request comment from an evidence file; exits 1 when a proof is broken.
    Report {
        /// The evidence file the adapters wrote.
        #[arg(long)]
        evidence: PathBuf,
        /// The merge request's description, for its acceptance criteria.
        #[arg(long)]
        description: Option<PathBuf>,
        /// Exit 1 when a criterion in the description has no proof.
        #[arg(long)]
        require_all: bool,
    },
    /// Run every proof against base and head, and write the package: evidence, report, video, manifest.
    ///
    /// Exits 0 when every proof holds, 1 when one is broken, 2 when the guard refused the package, 3 when a
    /// criterion has no proof and --require-all is set.
    Run {
        /// The commit the merge request goes into.
        #[arg(long)]
        base: String,
        /// The merge request's commit.
        #[arg(long, default_value = "HEAD")]
        head: String,
        /// The repository.
        #[arg(long, default_value = ".")]
        repo: PathBuf,
        /// Where the package goes; .changeproof/<head> in the repository by default.
        #[arg(long)]
        out: Option<PathBuf>,
        /// The merge request's description, for its acceptance criteria.
        #[arg(long)]
        description: Option<PathBuf>,
        /// A changeproof.toml to use instead of the one in the head commit, to try a merge request as it is.
        #[arg(long)]
        config: Option<PathBuf>,
        /// The merge request's title for the film; the head commit's subject when left out.
        #[arg(long)]
        title: Option<String>,
        /// The ticket the change is for, as Markdown: its problem opens the film, and its acceptance criteria,
        /// when it has them, are the film's in its own words.
        #[arg(long)]
        ticket: Option<PathBuf>,
        /// A folder copied into both sides before anything runs, laid out as the repository is: proofs for a
        /// merge request that has none yet, to try it as it is.
        #[arg(long)]
        proofs: Option<PathBuf>,
        /// Exit 3 when a criterion in the description has no proof.
        #[arg(long)]
        require_all: bool,
    },
    /// Rebuild a package's video, reports and manifest from its evidence.json, without running the proofs.
    Compose {
        /// The package folder.
        out: PathBuf,
        /// The merge request's description, for its acceptance criteria.
        #[arg(long)]
        description: Option<PathBuf>,
        /// The merge request's title for the film; the one the package has when left out.
        #[arg(long)]
        title: Option<String>,
    },
    /// Put the package on the merge request as one comment, replaced on every run: the film, the changed
    /// screens and the report. The package is guarded again first; exits 2 when it is refused.
    ///
    /// The token comes from CHANGEPROOF_TOKEN, or GITHUB_TOKEN, GITLAB_TOKEN or FORGEJO_TOKEN.
    Publish {
        /// The package folder.
        package: PathBuf,
        #[arg(long, value_enum)]
        forge: publish::Forge,
        /// owner/name on GitHub and Forgejo, the project's path or id on GitLab.
        #[arg(long)]
        repo: String,
        /// The pull or merge request's number.
        #[arg(long)]
        number: u64,
        /// The forge's API, such as the /api/v1 of a Forgejo; GitHub's and GitLab's are known.
        #[arg(long)]
        api: Option<String>,
        /// Where the film is served, for a forge that takes no uploads (GitHub).
        #[arg(long)]
        film_url: Option<String>,
        /// Where the page a reviewer operates is served.
        #[arg(long)]
        page_url: Option<String>,
        /// On GitHub, the branch that keeps the pictures of the comments; the token must be able to write to it.
        #[arg(long)]
        media_branch: Option<String>,
        /// Where the card goes: a comment of its own, or on top of the description, above the author's words.
        #[arg(long, value_enum, default_value = "comment")]
        place: publish::Place,
        /// Text that must never appear. Repeat for more.
        #[arg(long)]
        deny: Vec<String>,
    },
    /// Scan files of a package for secrets and denylisted text; exits 1 on any finding.
    Guard {
        files: Vec<PathBuf>,
        /// Text that must never appear, such as a real customer's domain. Repeat for more.
        #[arg(long)]
        deny: Vec<String>,
    },
}

fn main() -> Result<ExitCode> {
    match Cli::parse().command {
        Command::Report { evidence, description, require_all } => {
            let json = std::fs::read_to_string(&evidence).with_context(|| format!("cannot read {}", evidence.display()))?;
            let evidence = Evidence::parse(&json)?;
            let description = match description {
                Some(path) => own_words(&std::fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?),
                None => String::new(),
            };
            let report = report::render(&evidence, &description);
            print!("{}", report.markdown);
            let fails = report.broken > 0 || (require_all && report.without_proof > 0);
            Ok(if fails { ExitCode::FAILURE } else { ExitCode::SUCCESS })
        }
        Command::Run { base, head, repo, out, description, config, title, ticket, proofs, require_all } => {
            let (out, ending) = run::run(&run::Request { repo, base, head, out, description, config, proofs, ticket, title, require_all })?;
            println!("{}", out.display());
            Ok(ExitCode::from(match ending {
                run::Ending::Proven => 0,
                run::Ending::Broken => 1,
                run::Ending::Refused => 2,
                run::Ending::WithoutProof => 3,
            }))
        }
        Command::Compose { out, description, title } => {
            run::recompose(&out, description.as_deref(), title.as_deref())?;
            println!("{}", out.display());
            Ok(ExitCode::SUCCESS)
        }
        Command::Publish { package, forge, repo, number, api, film_url, page_url, media_branch, place, deny } => {
            let findings = run::scan(&package, &deny)?;
            if !findings.is_empty() {
                for f in &findings {
                    eprintln!("refused: {} in {}", f.what, f.source);
                }
                return Ok(ExitCode::from(2));
            }
            let api = match api {
                Some(api) => api,
                None => publish::default_api(forge)?,
            };
            let target =
                publish::Target { forge, api, repo, number, token: publish::token(forge)?, film_url, page_url, media_branch, place };
            println!("{}", publish::publish(&package, &target)?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Guard { files, deny } => {
            let mut findings = Vec::new();
            for file in &files {
                let text = std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
                findings.extend(guard::scan(&file.display().to_string(), &text, &deny));
            }
            for f in &findings {
                eprintln!("refused: {} in {}", f.what, f.source);
            }
            Ok(if findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
        }
    }
}
