use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

/// One request the fake forge got.
#[derive(Debug, Clone)]
struct Seen {
    method: String,
    path: String,
    body: String,
}

/// The number under which the fake forge keeps the description of the merge request.
const DESCRIPTION: u64 = 0;

/// A forge that keeps comments in memory and answers the calls changeproof makes.
struct Forge {
    address: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    comments: Arc<Mutex<Vec<(u64, String)>>>,
}

impl Forge {
    fn start(existing: &[&str]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let comments =
            Arc::new(Mutex::new(existing.iter().enumerate().map(|(i, b)| (100 + i as u64, (*b).to_owned())).collect::<Vec<_>>()));
        let (s, c, a) = (seen.clone(), comments.clone(), address.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (s, c, a) = (s.clone(), c.clone(), a.clone());
                std::thread::spawn(move || serve(stream, &s, &c, &a));
            }
        });
        Self { address, seen, comments }
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    fn comments(&self) -> Vec<(u64, String)> {
        self.comments.lock().unwrap().clone()
    }
}

fn serve(stream: TcpStream, seen: &Mutex<Vec<Seen>>, comments: &Mutex<Vec<(u64, String)>>, address: &str) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut writer = stream;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let mut parts = line.split_whitespace();
        let (method, path) = (parts.next().unwrap_or_default().to_owned(), parts.next().unwrap_or_default().to_owned());
        let mut length = 0;
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).unwrap();
            if header == "\r\n" || header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let body = String::from_utf8_lossy(&body).into_owned();
        seen.lock().unwrap().push(Seen { method: method.clone(), path: path.clone(), body: body.clone() });
        let answer = answer(&method, &path, &body, comments, address);
        let text = answer.to_string();
        write!(writer, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{text}", text.len()).unwrap();
    }
}

fn answer(method: &str, path: &str, body: &str, comments: &Mutex<Vec<(u64, String)>>, address: &str) -> Value {
    let route = path.split('?').next().unwrap_or(path);
    let mut comments = comments.lock().unwrap();
    let text = || serde_json::from_str::<Value>(body).ok().and_then(|v| v["body"].as_str().map(str::to_owned)).unwrap_or_default();
    if route.ends_with("/uploads") {
        let name = body.split("filename=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("file");
        return json!({ "full_path": format!("/-/project/1/uploads/abc/{name}") });
    }
    if route.ends_with("/assets") {
        let name = body.split("filename=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("file");
        return json!({ "browser_download_url": format!("{address}/attachments/{name}") });
    }
    if let Some((_, object)) = route.split_once("/git/") {
        return match object {
            "matching-refs/heads/pictures" => {
                json!([{ "ref": "refs/heads/pictures-of-old", "object": { "sha": "wrong" } }, { "ref": "refs/heads/pictures", "object": { "sha": "last" } }])
            }
            _ if object.starts_with("matching-refs/") => json!([]),
            "commits/last" => json!({ "tree": { "sha": "last-tree" } }),
            _ => json!({ "sha": format!("new-{object}") }),
        };
    }
    let request = route.rsplit('/').nth(1).is_some_and(|kind| kind == "pulls" || kind == "merge_requests");
    if request {
        let field = if route.contains("merge_requests") { "description" } else { "body" };
        if method != "GET" {
            let new = serde_json::from_str::<Value>(body).unwrap()[field].as_str().unwrap().to_owned();
            comments.retain(|(id, _)| *id != DESCRIPTION);
            comments.push((DESCRIPTION, new));
        }
        let now = comments.iter().find(|(id, _)| *id == DESCRIPTION).map_or("Why it matters.", |(_, b)| b);
        return json!({ field: now });
    }
    match method {
        "DELETE" => {
            let id: u64 = route.rsplit('/').next().unwrap().parse().unwrap();
            comments.retain(|(i, _)| *i != id);
            Value::Null
        }
        "GET" => Value::Array(comments.iter().filter(|(id, _)| *id != DESCRIPTION).map(|(id, b)| json!({ "id": id, "body": b })).collect()),
        "POST" => {
            let id = 200 + comments.len() as u64;
            comments.push((id, text()));
            json!({ "id": id })
        }
        "PATCH" | "PUT" => {
            let id: u64 = route.rsplit('/').next().unwrap().parse().unwrap();
            let new = text();
            if let Some(c) = comments.iter_mut().find(|(i, _)| *i == id) {
                c.1 = new;
            }
            json!({ "id": id })
        }
        _ => Value::Null,
    }
}

/// A package with a report, a film and one changed screen.
fn package() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    std::fs::write(p.join("report.md"), "<!-- changeproof -->\n## Proof\n\n`aaa` → `bbb`\n\n| The total | screen | ✅ |\n").unwrap();
    std::fs::write(p.join("proof.mp4"), b"not really a film").unwrap();
    std::fs::create_dir_all(p.join("before/web")).unwrap();
    std::fs::create_dir_all(p.join("after/web")).unwrap();
    for f in ["before/web/t.png", "after/web/t.png", "after/web/t-zoom-before.png", "after/web/t-zoom-after.png"] {
        std::fs::write(p.join(f), b"png").unwrap();
    }
    let proof = |side: &str, observed: &str| json!({"id":"visual:t","surface":"visual","criterion":"The total","side":side,"outcome":"passed","media":format!("{side}/web/t.png"),"observed":observed});
    let evidence = json!({"version":1,"base":"a","head":"b","proofs":[proof("before","x"), proof("after","y")]});
    std::fs::write(p.join("evidence.json"), evidence.to_string()).unwrap();
    dir
}

fn publish(package: &Path, forge: &str, api: &str, repo: &str, extra: &[&str]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_changeproof"))
        .arg("publish")
        .arg(package)
        .args(["--forge", forge, "--api", api, "--repo", repo, "--number", "7"])
        .args(extra)
        .env("CHANGEPROOF_TOKEN", "test-token")
        .env_remove("GITHUB_SERVER_URL")
        .output()
        .unwrap();
    (output.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

#[test]
fn on_gitlab_the_film_plays_in_the_note_and_a_second_run_replaces_it() {
    let forge = Forge::start(&["a person's note"]);
    let package = package();
    let api = format!("{}/api/v4", forge.address);
    assert_eq!(publish(package.path(), "gitlab", &api, "group/shop", &[]).0, 0);
    assert_eq!(publish(package.path(), "gitlab", &api, "group/shop", &[]).0, 0);
    let comments = forge.comments();
    assert_eq!(comments.len(), 2, "{comments:?}");
    assert_eq!(comments[0].1, "a person's note");
    let ours = &comments[1].1;
    assert!(ours.contains(&format!("![The film of this change]({}/-/project/1/uploads/abc/proof.mp4)", forge.address)), "{ours}");
    assert!(ours.contains("| The total | ![before]("), "{ours}");
    assert!(ours.contains("t-zoom-after.png)"), "{ours}");
    let seen = forge.seen();
    let note = format!("/projects/group%2Fshop/merge_requests/7/notes/{}", comments[1].0);
    assert!(seen.iter().any(|s| s.method == "PUT" && s.path.ends_with(&note)), "{seen:?}");
    assert!(seen.iter().all(|s| !s.path.contains("group/shop")));
}

#[test]
fn on_forgejo_the_film_is_an_attachment_of_the_comment() {
    let forge = Forge::start(&[]);
    let package = package();
    let api = format!("{}/api/v1", forge.address);
    let (code, said) = publish(package.path(), "forgejo", &api, "webgrip/shop", &[]);
    assert_eq!(code, 0, "{said}");
    let comments = forge.comments();
    assert_eq!(comments.len(), 1);
    assert!(comments[0].1.contains(&format!("▶ [Watch the film]({}/attachments/proof.mp4)", forge.address)), "{comments:?}");
    let seen = forge.seen();
    assert!(seen.iter().any(|s| s.method == "POST"
        && s.path == "/api/v1/repos/webgrip/shop/issues/comments/200/assets"
        && s.body.contains("name=\"attachment\"")));
    assert!(seen.iter().any(|s| s.method == "PATCH" && s.path == "/api/v1/repos/webgrip/shop/issues/comments/200"));
}

#[test]
fn on_github_the_film_is_a_link_and_nothing_is_uploaded() {
    let forge = Forge::start(&["<!-- changeproof -->\n## Proof\nold"]);
    let package = package();
    let (code, said) = publish(package.path(), "github", &forge.address, "webgrip/shop", &["--film-url", "https://example.test/run/1"]);
    assert_eq!(code, 0, "{said}");
    let comments = forge.comments();
    assert_eq!(comments.len(), 1);
    assert!(comments[0].1.contains("▶ [Watch the film](https://example.test/run/1)"), "{comments:?}");
    assert!(!comments[0].1.contains("old"));
    assert!(forge.seen().iter().all(|s| !s.path.contains("assets") && !s.path.contains("uploads")));
}

#[test]
fn on_github_the_card_shows_a_picture_kept_on_its_own_branch() {
    for (branch, parents, base, moves) in [
        ("fresh", "\"parents\":[]", false, ("POST", "/repos/webgrip/shop/git/refs")),
        ("pictures", "\"parents\":[\"last\"]", true, ("PATCH", "/repos/webgrip/shop/git/refs/heads/pictures")),
    ] {
        let forge = Forge::start(&[]);
        let package = package();
        std::fs::write(package.path().join("card.png"), b"png").unwrap();
        std::fs::write(package.path().join("card.md"), "<!-- changeproof -->\n## 1 of 1 shown working\n\nWhy.\n").unwrap();
        let extra = ["--media-branch", branch, "--page-url", "https://example.test/page"];
        let (code, said) = publish(package.path(), "github", &forge.address, "webgrip/shop", &extra);
        assert_eq!(code, 0, "{said}");
        let comment = &forge.comments()[0].1;
        assert!(comment.starts_with("<!-- changeproof -->\n## 1 of 1 shown working\n\n[![The change, before and now](https://github.com/webgrip/shop/raw/new-commits/7/card.png)](https://example.test/page)\n\n**[Try it yourself](https://example.test/page)**\n"), "{comment}");
        let seen = forge.seen();
        let sent = |method: &str, path: &str| {
            seen.iter().find(|s| s.method == method && s.path == path).unwrap_or_else(|| panic!("{method} {path}: {seen:?}")).body.clone()
        };
        assert!(sent("POST", "/repos/webgrip/shop/git/commits").contains(parents));
        assert_eq!(sent("POST", "/repos/webgrip/shop/git/trees").contains("\"base_tree\":\"last-tree\""), base);
        assert!(sent(moves.0, moves.1).contains("\"sha\":\"new-commits\""));
    }
}

#[test]
fn a_package_the_guard_refuses_is_never_sent() {
    let forge = Forge::start(&[]);
    let package = package();
    let (code, said) = publish(package.path(), "github", &forge.address, "webgrip/shop", &["--deny", "aaa"]);
    assert_eq!(code, 2, "{said}");
    assert!(forge.seen().is_empty());
}

#[test]
fn the_card_goes_on_top_of_the_description_and_replaces_an_earlier_comment() {
    for (forge_name, base, film) in [
        ("github", "", "[Watch the film](https://example.test/film)"),
        ("gitlab", "/api/v4", "![The film of this change]("),
        ("forgejo", "/api/v1", "▶ [Watch the film]("),
    ] {
        let forge = Forge::start(&["<!-- changeproof -->\n## Proof\nold", "a person's note"]);
        let package = package();
        let api = format!("{}{base}", forge.address);
        let extra = ["--place", "description", "--page-url", "https://example.test/page", "--film-url", "https://example.test/film"];
        for _ in 0..2 {
            let (code, said) = publish(package.path(), forge_name, &api, "webgrip/shop", &extra);
            assert_eq!((code, said.trim()), (0, "description"), "{forge_name}");
        }
        let comments = forge.comments();
        assert_eq!(comments.iter().filter(|(id, _)| *id != DESCRIPTION).map(|(_, b)| b.as_str()).collect::<Vec<_>>(), ["a person's note"]);
        let text = &comments.iter().find(|(id, _)| *id == DESCRIPTION).unwrap().1;
        assert!(text.starts_with("<!-- changeproof -->") && text.ends_with("\n\nWhy it matters.\n"), "{text}");
        assert_eq!(text.matches("Try it yourself").count(), 1, "{text}");
        assert!(text.contains(film), "{text}");
    }
}
