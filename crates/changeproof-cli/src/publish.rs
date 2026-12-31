use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use changeproof_core::evidence::{Evidence, Side, Surface};
use changeproof_core::publish::{Links, Screen, comment, describe, is_ours};
use changeproof_core::verdict::{Verdict, judge};
use serde_json::{Value, json};

/// Which forge the merge request lives on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Forge {
    Github,
    Gitlab,
    Forgejo,
}

/// Where the card goes on the merge request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Place {
    Comment,
    Description,
}

/// What `changeproof publish` needs: where the merge request is and how to reach its forge.
#[derive(Debug)]
pub struct Target {
    pub forge: Forge,
    pub api: String,
    pub repo: String,
    pub number: u64,
    pub token: String,
    pub film_url: Option<String>,
    pub page_url: Option<String>,
    pub media_branch: Option<String>,
    pub place: Place,
}

/// Writes or replaces changeproof's card on the merge request, in a comment or on top of the description, with the
/// film and the changed screens uploaded where the forge keeps uploads. Returns what it wrote. A card in the
/// description replaces the comment of an earlier run.
pub fn publish(package: &Path, target: &Target) -> Result<String> {
    let report = std::fs::read_to_string(package.join("report.md")).with_context(|| format!("{} holds no report.md", package.display()))?;
    let card = std::fs::read_to_string(package.join("card.md")).ok();
    let written = |links: &Links| comment(card.as_deref(), &report, links);
    let evidence = Evidence::parse(&std::fs::read_to_string(package.join("evidence.json"))?)?;
    let forge = Client::new(target);
    let existing = forge.find()?;
    let mut links = Links { film_url: target.film_url.clone(), page_url: target.page_url.clone(), ..Links::default() };
    let film = package.join("proof.mp4");
    let mut stale = None;
    let described = target.place == Place::Description;
    let id = match (target.forge, existing) {
        (_, Some(old)) if described => {
            stale = Some(old);
            String::new()
        }
        (Forge::Forgejo, None) if !described => forge.create(&written(&Links::default()))?,
        (_, found) => found.unwrap_or_default(),
    };
    if film.exists() && target.forge != Forge::Github {
        let url = forge.upload(&film, &id)?;
        links.film_embed = Some(match target.forge {
            Forge::Gitlab => format!("![The film of this change]({url})"),
            _ => format!("▶ [Watch the film]({url})"),
        });
    }
    let picture = package.join("card.png");
    if picture.exists() {
        links.picture = match (target.forge, &target.media_branch) {
            (Forge::Github, Some(branch)) => Some(forge.keep(&picture, branch)?),
            (Forge::Github, None) => None,
            _ => Some(forge.upload(&picture, &id)?),
        };
    }
    if target.forge != Forge::Github && links.picture.is_none() {
        for (criterion, before, after) in changed_screens(&evidence) {
            let before = forge.upload(&package.join(before), &id)?;
            let after = forge.upload(&package.join(after), &id)?;
            links.screens.push(Screen { criterion, before, after });
        }
    }
    if described {
        forge.write_description(&describe(&forge.description()?, card.as_deref(), &report, &links))?;
        if let Some(old) = stale {
            forge.send("DELETE", &forge.comment_url(&old), None)?;
        }
        return Ok("description".to_owned());
    }
    let body = written(&links);
    let id = if id.is_empty() { forge.create(&body)? } else { forge.update(&id, &body).map(|()| id)? };
    Ok(format!("comment {id}"))
}

/// The zoomed pictures of every screen that changed, before and after.
fn changed_screens(evidence: &Evidence) -> Vec<(String, String, String)> {
    judge(evidence)
        .into_iter()
        .filter(|j| j.surface == Surface::Visual && j.verdict == Verdict::Shown)
        .filter_map(|j| {
            let after = j.after.filter(|a| a.side == Side::After)?.media.clone()?;
            Some((j.criterion.to_owned(), after.replace(".png", "-zoom-before.png"), after.replace(".png", "-zoom-after.png")))
        })
        .collect()
}

struct Client<'a> {
    target: &'a Target,
    agent: ureq::Agent,
}

impl<'a> Client<'a> {
    fn new(target: &'a Target) -> Self {
        let local = target.api.contains("://127.0.0.1") || target.api.contains("://localhost");
        let mut config = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(120))).http_status_as_error(false);
        if local {
            config = config.proxy(None);
        }
        Self { target, agent: config.build().into() }
    }

    fn base(&self) -> String {
        let api = self.target.api.trim_end_matches('/');
        match self.target.forge {
            Forge::Gitlab => format!("{api}/projects/{}/merge_requests/{}/notes", urlencode(&self.target.repo), self.target.number),
            Forge::Github | Forge::Forgejo => format!("{api}/repos/{}/issues/{}/comments", self.target.repo, self.target.number),
        }
    }

    fn comment_url(&self, id: &str) -> String {
        let api = self.target.api.trim_end_matches('/');
        match self.target.forge {
            Forge::Gitlab => format!("{}/{id}", self.base()),
            Forge::Github | Forge::Forgejo => format!("{api}/repos/{}/issues/comments/{id}", self.target.repo),
        }
    }

    /// The merge request itself: its address, and the field that holds the description.
    fn request(&self) -> (String, &'static str) {
        let api = self.target.api.trim_end_matches('/');
        match self.target.forge {
            Forge::Gitlab => {
                (format!("{api}/projects/{}/merge_requests/{}", urlencode(&self.target.repo), self.target.number), "description")
            }
            Forge::Github | Forge::Forgejo => (format!("{api}/repos/{}/pulls/{}", self.target.repo, self.target.number), "body"),
        }
    }

    fn description(&self) -> Result<String> {
        let (url, field) = self.request();
        Ok(self.send("GET", &url, None)?[field].as_str().unwrap_or_default().to_owned())
    }

    fn write_description(&self, text: &str) -> Result<()> {
        let (url, field) = self.request();
        let method = if self.target.forge == Forge::Gitlab { "PUT" } else { "PATCH" };
        self.send(method, &url, Some(&json!({ field: text })))?;
        Ok(())
    }

    fn auth(&self) -> (&'static str, String) {
        match self.target.forge {
            Forge::Gitlab => ("PRIVATE-TOKEN", self.target.token.clone()),
            Forge::Github => ("Authorization", format!("Bearer {}", self.target.token)),
            Forge::Forgejo => ("Authorization", format!("token {}", self.target.token)),
        }
    }

    fn send(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value> {
        let (name, value) = self.auth();
        let json = body.map(Value::to_string).unwrap_or_default();
        let kind = "application/json";
        let response = match (method, body) {
            ("GET", _) => self.agent.get(url).header(name, &value).header("Accept", kind).call(),
            ("DELETE", None) => self.agent.delete(url).header(name, &value).header("Accept", kind).call(),
            ("POST", Some(_)) => self.agent.post(url).header(name, &value).header("Content-Type", kind).send(json.as_bytes()),
            ("PATCH", Some(_)) => self.agent.patch(url).header(name, &value).header("Content-Type", kind).send(json.as_bytes()),
            ("PUT", Some(_)) => self.agent.put(url).header(name, &value).header("Content-Type", kind).send(json.as_bytes()),
            _ => bail!("{method} needs a body"),
        };
        read(response.with_context(|| format!("cannot reach {url}"))?, method, url)
    }

    /// changeproof's comment on the merge request, if it wrote one.
    fn find(&self) -> Result<Option<String>> {
        for page in 1..=50 {
            let url = format!("{}?per_page=100&page={page}", self.base());
            let comments = self.send("GET", &url, None)?;
            let list = comments.as_array().cloned().unwrap_or_default();
            if let Some(found) = list.iter().find(|c| c["body"].as_str().is_some_and(is_ours)) {
                return Ok(Some(id_of(&found["id"])));
            }
            if list.len() < 100 {
                break;
            }
        }
        Ok(None)
    }

    fn create(&self, body: &str) -> Result<String> {
        let made = self.send("POST", &self.base(), Some(&json!({ "body": body })))?;
        Ok(id_of(&made["id"]))
    }

    fn update(&self, id: &str, body: &str) -> Result<()> {
        let method = if self.target.forge == Forge::Gitlab { "PUT" } else { "PATCH" };
        self.send(method, &self.comment_url(id), Some(&json!({ "body": body })))?;
        Ok(())
    }

    /// Puts a picture on a branch of its own that shares no history with the code, and returns the address of
    /// exactly this version. GitHub's API takes no uploads for comments.
    fn keep(&self, file: &Path, branch: &str) -> Result<String> {
        let git = format!("{}/repos/{}/git", self.target.api.trim_end_matches('/'), self.target.repo);
        let bytes = std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
        let blob = self.send("POST", &format!("{git}/blobs"), Some(&json!({ "content": STANDARD.encode(bytes), "encoding": "base64" })))?;
        let path = format!("{}/card.png", self.target.number);
        let last = self.send("GET", &format!("{git}/matching-refs/heads/{branch}"), None)?;
        let name = format!("refs/heads/{branch}");
        let parent = last.as_array().into_iter().flatten().find(|r| r["ref"] == name.as_str()).and_then(|r| r["object"]["sha"].as_str());
        let mut tree = json!({ "tree": [{ "path": path, "mode": "100644", "type": "blob", "sha": blob["sha"] }] });
        if let Some(parent) = parent {
            tree["base_tree"] = self.send("GET", &format!("{git}/commits/{parent}"), None)?["tree"]["sha"].clone();
        }
        let tree = self.send("POST", &format!("{git}/trees"), Some(&tree))?;
        let message = format!("Picture of the change in #{}", self.target.number);
        let parents: Vec<&str> = parent.into_iter().collect();
        let commit =
            self.send("POST", &format!("{git}/commits"), Some(&json!({ "message": message, "tree": tree["sha"], "parents": parents })))?;
        let sha = commit["sha"].as_str().context("GitHub gave the picture no commit")?;
        match parent {
            Some(_) => self.send("PATCH", &format!("{git}/{name}"), Some(&json!({ "sha": sha })))?,
            None => self.send("POST", &format!("{git}/refs"), Some(&json!({ "ref": name, "sha": sha })))?,
        };
        let server = std::env::var("GITHUB_SERVER_URL").unwrap_or_else(|_| "https://github.com".to_owned());
        Ok(format!("{server}/{}/raw/{sha}/{path}", self.target.repo))
    }

    /// Uploads a file where the forge keeps files for comments and returns its address.
    fn upload(&self, file: &Path, comment: &str) -> Result<String> {
        let api = self.target.api.trim_end_matches('/');
        let (url, field) = match self.target.forge {
            Forge::Gitlab => (format!("{api}/projects/{}/uploads", urlencode(&self.target.repo)), "file"),
            Forge::Forgejo if comment.is_empty() => {
                (format!("{api}/repos/{}/issues/{}/assets", self.target.repo, self.target.number), "attachment")
            }
            Forge::Forgejo => (format!("{}/assets", self.comment_url(comment)), "attachment"),
            Forge::Github => bail!("GitHub takes no uploads for comments; give --film-url"),
        };
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        let bytes = std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
        let boundary = "changeproof-boundary-7d1f";
        let kind = if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4")) { "video/mp4" } else { "image/png" };
        let mut body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{name}\"\r\nContent-Type: {kind}\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(&bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let (header, value) = self.auth();
        let response = self
            .agent
            .post(&url)
            .header(header, &value)
            .header("Content-Type", &format!("multipart/form-data; boundary={boundary}"))
            .send(&body[..])
            .with_context(|| format!("cannot reach {url}"))?;
        let answer = read(response, "POST", &url)?;
        match self.target.forge {
            Forge::Gitlab => {
                let path = answer["full_path"].as_str().or_else(|| answer["url"].as_str()).unwrap_or_default();
                let origin = api.split("/api/").next().unwrap_or(api);
                Ok(if path.starts_with("http") { path.to_owned() } else { format!("{origin}{path}") })
            }
            _ => Ok(answer["browser_download_url"].as_str().unwrap_or_default().to_owned()),
        }
    }
}

fn read(mut response: ureq::http::Response<ureq::Body>, method: &str, url: &str) -> Result<Value> {
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().unwrap_or_default();
    if status >= 400 {
        let hint = match status {
            401 => " (the token is missing or wrong)",
            403 => " (the token may not write comments here)",
            404 => " (no such merge request, or the token cannot see it)",
            _ => "",
        };
        bail!("{method} {url} answered {status}{hint}: {}", text.chars().take(300).collect::<String>());
    }
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn id_of(value: &Value) -> String {
    value.as_u64().map_or_else(|| value.as_str().unwrap_or_default().to_owned(), |n| n.to_string())
}

fn urlencode(text: &str) -> String {
    text.replace('/', "%2F")
}

/// The token from `CHANGEPROOF_TOKEN`, or the forge's usual variable.
pub fn token(forge: Forge) -> Result<String> {
    let usual = match forge {
        Forge::Github => "GITHUB_TOKEN",
        Forge::Gitlab => "GITLAB_TOKEN",
        Forge::Forgejo => "FORGEJO_TOKEN",
    };
    std::env::var("CHANGEPROOF_TOKEN")
        .or_else(|_| std::env::var(usual))
        .map_err(|_| anyhow::anyhow!("set CHANGEPROOF_TOKEN or {usual} to a token that may comment on the merge request"))
}

/// The forge's API when none is given: GitHub's and GitLab's public ones; Forgejo has none.
pub fn default_api(forge: Forge) -> Result<String> {
    match forge {
        Forge::Github => Ok(std::env::var("GITHUB_API_URL").unwrap_or_else(|_| "https://api.github.com".to_owned())),
        Forge::Gitlab => Ok(std::env::var("CI_API_V4_URL").unwrap_or_else(|_| "https://gitlab.com/api/v4".to_owned())),
        Forge::Forgejo => std::env::var("GITHUB_API_URL")
            .or_else(|_| std::env::var("FORGEJO_API_URL"))
            .map_err(|_| anyhow::anyhow!("give --api, such as https://forgejo.example/api/v1")),
    }
}
