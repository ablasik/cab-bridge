//! Shows the finished website on this computer: a browser loads WebAssembly only from a server.

use std::path::{Component, Path};

use tiny_http::{Header, Response, Server};

use crate::{Done, root};

const ADDRESS: &str = "127.0.0.1:1430";

fn kind(file: &Path) -> &'static str {
    match file.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("ttf") => "font/ttf",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

/// The file inside the site that an address means. None: it leads out of it.
fn inside(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next()?.trim_start_matches('/');
    let plain = Path::new(path)
        .components()
        .all(|c| matches!(c, Component::Normal(_)));
    let end = if path.is_empty() || path.ends_with('/') {
        "index.html"
    } else {
        ""
    };
    plain.then(|| format!("{path}{end}"))
}

pub fn serve() -> Done {
    let folder = root().join("build/site");
    if !folder.join("index.html").exists() {
        return Err("no site yet: cargo run --release -p dragon-bridge-site".into());
    }
    let server = Server::http(ADDRESS).map_err(|e| format!("{ADDRESS}: {e}"))?;
    println!("http://{ADDRESS}, ends with Ctrl+C");
    for request in server.incoming_requests() {
        let file = inside(request.url()).map(|path| folder.join(path));
        let found = file.and_then(|f| Some((std::fs::read(&f).ok()?, kind(&f))));
        let sent = match found {
            Some((data, kind)) => {
                let header = Header::from_bytes("Content-Type", kind);
                let header = header.map_err(|()| "a header that is not allowed")?;
                request.respond(Response::from_data(data).with_header(header))
            }
            None => request.respond(Response::from_string("not found").with_status_code(404)),
        };
        // The browser may have gone away in between.
        if let Err(e) = sent {
            eprintln!("{e}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn only_files_of_the_site_are_shown() {
        assert_eq!(inside("/").as_deref(), Some("index.html"));
        assert_eq!(inside("/build/?a=1").as_deref(), Some("build/index.html"));
        assert_eq!(inside("/web.wasm").as_deref(), Some("web.wasm"));
        assert!(inside("/../secret").is_none() && inside("/a/../../b").is_none());
    }
}
