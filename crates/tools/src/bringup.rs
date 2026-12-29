//! The settings page of the firmware without a board: <http://localhost:8123/?scene=fresh&tab=4> with the scene fresh, good,
//! faults or panel.

use std::fs;
use std::path::Path;

use tiny_http::{Header, Method, Response, Server};

use crate::firmware::compiler;
use crate::{Done, Error, command, root};

/// The part of a source file between the first `start` and the last `end`.
fn between(file: &str, start: &str, end: &str) -> Result<String, Error> {
    let path = root().join("src-firmware/firmware").join(file);
    let source = fs::read_to_string(path)?;
    let found = source
        .split_once(start)
        .and_then(|(_, rest)| rest.rsplit_once(end));
    let (text, _) = found.ok_or_else(|| format!("{file}: no text between {start} and {end}"))?;
    Ok(text.into())
}

fn page(binary: &Path, args: &[&str]) -> Result<Vec<u8>, Error> {
    let out = command(&binary.to_string_lossy()).args(args).output()?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into())
    }
}

fn serve(binary: &Path) -> Done {
    let script = between("htmx.js.h", "R\"JS(", ")JS\"")?;
    let styles = [
        between("web_art.h", "(", ")")?,
        between("desk.css.h", "(", ")")?,
    ]
    .join("\n");
    let server = Server::http("127.0.0.1:8123").map_err(|e| e.to_string())?;
    println!("http://localhost:8123/?tab=4");
    let (mut scene, mut lamp) = ("fresh".to_owned(), "-1".to_owned());
    for mut request in server.incoming_requests() {
        let url = request.url().to_owned();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let mut body = String::new();
        request.as_reader().read_to_string(&mut body)?;
        let sent = if body.is_empty() { query } else { &body };
        let value = |of: &str, name: &str| {
            let mut all = form_urlencoded::parse(of.as_bytes());
            all.find(|(k, _)| k == name).map(|(_, v)| v.into_owned())
        };
        let mut kind = "text/html; charset=utf-8";
        let answer = match path {
            "/desk.css" => {
                kind = "text/css; charset=utf-8";
                styles.clone().into_bytes()
            }
            _ if path.starts_with("/htmx") => {
                kind = "text/javascript";
                script.clone().into_bytes()
            }
            "/lamps" => {
                lamp = value(sent, "only").unwrap_or_else(|| "-1".into());
                Vec::new()
            }
            "/changed" | "/wifi/password" => {
                let part = path.rsplit('/').next().unwrap_or_default();
                page(binary, &[&scene, part, "0", "0", "-1", sent])?
            }
            _ if *request.method() == Method::Post => Vec::new(),
            _ => {
                if path == "/" {
                    scene = value(query, "scene").unwrap_or(scene);
                }
                let part = match path {
                    "/diagnosis" => "diagnosis",
                    "/live" => "live",
                    _ => "all",
                };
                let language = value(sent, "language").unwrap_or_else(|| "0".into());
                let tab = value(sent, "tab").unwrap_or_else(|| "0".into());
                page(binary, &[&scene, part, &language, &tab, &lamp])?
            }
        };
        let header = Header::from_bytes("Content-Type", kind).map_err(|()| "a wrong header")?;
        // A browser that went away is no reason to stop.
        if let Err(e) = request.respond(Response::from_data(answer).with_header(header)) {
            println!("{path}: {e}");
        }
    }
    Ok(())
}

pub fn run(cost: bool) -> Done {
    fs::create_dir_all(root().join("build"))?;
    let binary = root().join("build/bringup-harness");
    crate::run(
        command(&compiler())
            .args(["-std=c++17", "-O2", "-o"])
            .arg(&binary)
            .arg("prototypes/bringup/harness.cpp"),
    )?;
    if !cost {
        return serve(&binary);
    }
    for part in ["all", "live", "diagnosis"] {
        for scene in ["good", "fresh", "faults"] {
            let said = page(&binary, &[scene, part, "0", "4", "-1", "cost"])?;
            print!("{}", String::from_utf8_lossy(&said));
        }
    }
    Ok(())
}
