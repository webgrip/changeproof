use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use changeproof_core::evidence::Evidence;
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
                Some(path) => std::fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?,
                None => String::new(),
            };
            let report = report::render(&evidence, &description);
            print!("{}", report.markdown);
            let fails = report.broken > 0 || (require_all && report.without_proof > 0);
            Ok(if fails { ExitCode::FAILURE } else { ExitCode::SUCCESS })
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
