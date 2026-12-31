//! One request and its answer on a connection. Whoever comes may send anything, so everything has a limit.

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;
use core::net::Ipv4Addr;

/// The limit for a whole request. The longest one is a force curve.
pub const LIMIT: usize = 6 * 1024;
const HEADERS: usize = 40;
/// The largest form, the settings of eight levers, has about 60. Each field takes much more memory than the two bytes it needs in
/// a request.
const FIELDS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Field {
    name: String,
    value: String,
}

/// The two ends of a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ends {
    pub local: Ipv4Addr,
    pub remote: Ipv4Addr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    method: Method,
    path: String,
    headers: Vec<Field>,
    fields: Vec<Field>,
}

/// What the bytes received so far amount to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    /// The rest is still missing.
    Part,
    Whole(Request),
    /// Not for this server, or more than it takes.
    Bad,
}

/// Adds the fields of a form. False when there are more than the server takes.
fn add_fields(all: &mut Vec<Field>, text: &[u8]) -> bool {
    for (name, value) in form_urlencoded::parse(text) {
        if all.len() == FIELDS {
            return false;
        }
        all.push(Field {
            name: name.into_owned(),
            value: value.into_owned(),
        });
    }
    true
}

impl Request {
    pub fn read(bytes: &[u8]) -> Received {
        let mut headers = [httparse::EMPTY_HEADER; HEADERS];
        let mut head = httparse::Request::new(&mut headers);
        let start = match head.parse(bytes) {
            Ok(httparse::Status::Complete(start)) => start,
            Ok(httparse::Status::Partial) if bytes.len() < LIMIT => return Received::Part,
            Ok(httparse::Status::Partial) | Err(_) => return Received::Bad,
        };
        let method = match head.method {
            Some("GET") => Method::Get,
            Some("POST") => Method::Post,
            _ => return Received::Bad,
        };
        // Text only: what is none takes three times its length, once it is made into text.
        let headers = head.headers.iter().map(|header| {
            let value = core::str::from_utf8(header.value).ok()?;
            Some(Field {
                name: header.name.into(),
                value: value.into(),
            })
        });
        let Some(headers) = headers.collect::<Option<Vec<_>>>() else {
            return Received::Bad;
        };
        let target = head.path.unwrap_or_default();
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let mut request = Self {
            method,
            path: path.into(),
            headers,
            fields: Vec::new(),
        };
        if !add_fields(&mut request.fields, query.as_bytes()) {
            return Received::Bad;
        }
        let length = match request.header("Content-Length") {
            None => 0,
            Some(length) => match length.parse::<usize>() {
                Ok(length) => length,
                Err(_) => return Received::Bad,
            },
        };
        if start.saturating_add(length) > LIMIT {
            return Received::Bad;
        }
        let Some(body) = bytes.get(start..start + length) else {
            return Received::Part;
        };
        if core::str::from_utf8(body).is_err() || !add_fields(&mut request.fields, body) {
            return Received::Bad;
        }
        Received::Whole(request)
    }

    pub const fn method(&self) -> Method {
        self.method
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let header = headers.find(|header| header.name.eq_ignore_ascii_case(name));
        header.map(|header| header.value.as_str())
    }

    /// A field from the form or from the address.
    pub fn field(&self, name: &str) -> Option<&str> {
        let field = self.fields.iter().find(|field| field.name == name);
        field.map(|field| field.value.as_str())
    }

    pub fn has(&self, name: &str) -> bool {
        self.field(name).is_some()
    }

    /// Written as a browser or the app writes a number, and nothing else.
    pub fn number(&self, name: &str) -> Option<usize> {
        let text = self.field(name)?;
        let number = text.parse().ok()?;
        (format!("{number}") == text).then_some(number)
    }

    pub fn is_on(&self, name: &str) -> bool {
        self.field(name) == Some("1")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    BadRequest,
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict,
}

impl Status {
    pub const fn line(self) -> &'static str {
        match self {
            Self::Ok => "200 OK",
            Self::BadRequest => "400 Bad Request",
            Self::Unauthorized => "401 Unauthorized",
            Self::Forbidden => "403 Forbidden",
            Self::NotFound => "404 Not Found",
            Self::Conflict => "409 Conflict",
        }
    }
}

pub const TEXT: &str = "text/plain; charset=utf-8";
pub const HTML: &str = "text/html; charset=utf-8";
pub const CSS: &str = "text/css; charset=utf-8";
pub const SCRIPT: &str = "text/javascript; charset=utf-8";
pub const JSON: &str = "application/json";

/// What stands in the flash goes out from there.
pub type Body = Vec<Cow<'static, str>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    status: Status,
    kind: &'static str,
    headers: Vec<&'static str>,
    body: Body,
}

impl Response {
    pub const fn new(status: Status, kind: &'static str, body: Body) -> Self {
        Self {
            status,
            kind,
            headers: Vec::new(),
            body,
        }
    }

    pub fn text(status: Status, text: impl Into<Cow<'static, str>>) -> Self {
        Self::new(status, TEXT, Vec::from([text.into()]))
    }

    pub const fn status(&self) -> Status {
        self.status
    }

    pub const fn body(&self) -> &Body {
        &self.body
    }

    #[must_use]
    pub fn as_status(self, status: Status) -> Self {
        Self { status, ..self }
    }

    /// A whole line, such as "Cache-Control: no-store".
    #[must_use]
    pub fn with(mut self, header: &'static str) -> Self {
        self.headers.push(header);
        self
    }

    /// What goes out before the body. The connection ends with the answer.
    pub fn head(&self) -> String {
        let length: usize = self.body.iter().map(|part| part.len()).sum();
        let mut head = format!(
            "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {length}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n",
            self.status.line(),
            self.kind
        );
        for header in &self.headers {
            // Writing to a String cannot fail.
            writeln!(head, "{header}\r").unwrap_or_default();
        }
        head + "\r\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(text: &str) -> Request {
        match Request::read(text.as_bytes()) {
            Received::Whole(request) => request,
            Received::Part | Received::Bad => panic!("{text}"),
        }
    }

    #[test]
    fn a_form_is_read_from_the_address_and_the_body() {
        let text = "POST /save?tab=2 HTTP/1.1\r\nHost: 192.168.7.1\r\nx-cabbridge: 1\r\nContent-Length: 27\r\n\r\nssid=my+net%20%C5%BC&pass=1";
        let request = whole(text);
        assert_eq!(
            (request.method, request.path.as_str()),
            (Method::Post, "/save")
        );
        assert_eq!(request.header("X-CabBridge"), Some("1"));
        assert_eq!(request.field("ssid"), Some("my net ż"));
        assert_eq!(
            (request.number("tab"), request.is_on("pass")),
            (Some(2), true)
        );
        for end in 0..text.len() {
            assert_eq!(
                Request::read(&text.as_bytes()[..end]),
                Received::Part,
                "{end}"
            );
        }
    }

    #[test]
    fn what_is_no_request_ends_the_connection() {
        let long = format!("GET / HTTP/1.1\r\nCookie: {}", "x".repeat(LIMIT));
        let much = "POST / HTTP/1.1\r\nContent-Length: 99999\r\n\r\n";
        let minus = "POST / HTTP/1.1\r\nContent-Length: -1\r\n\r\n";
        for text in [
            "\u{16}\u{3}\u{1}",
            "PUT / HTTP/1.1\r\n\r\n",
            much,
            minus,
            &long,
        ] {
            assert_eq!(Request::read(text.as_bytes()), Received::Bad, "{text:.40}");
        }
        assert_eq!(
            whole("GET /?a=01&b=+1&c=1 HTTP/1.1\r\n\r\n").number("a"),
            None
        );
    }

    /// Thousands of them fit into a request and would take the whole memory of the Pico. Nobody has said a password yet.
    #[test]
    fn a_request_with_too_many_fields_is_refused() {
        let post = |query: usize, body: usize| {
            let (query, body) = ("a&".repeat(query), "a&".repeat(body));
            let length = body.len();
            format!("POST /?{query} HTTP/1.1\r\nContent-Length: {length}\r\n\r\n{body}")
        };
        for (query, body) in [(FIELDS + 1, 0), (0, FIELDS + 1), (FIELDS, 1), (2800, 3000)] {
            let text = post(query, body);
            let read = Request::read(text.as_bytes());
            assert_eq!(read, Received::Bad, "{query} and {body}");
        }
        assert_eq!(whole(&post(FIELDS - 1, 1)).fields.len(), FIELDS);
    }

    /// Four visitors with a long head and a long body each took more memory than is free.
    #[test]
    fn the_head_and_the_body_share_one_limit() {
        let post = |body: usize| {
            let cookie = "x".repeat(LIMIT / 2);
            format!("POST / HTTP/1.1\r\nCookie: {cookie}\r\nContent-Length: {body}\r\n\r\n")
        };
        let room = LIMIT - post(1000).len();
        assert_eq!(Request::read(post(room).as_bytes()), Received::Part);
        for body in [room + 1, usize::MAX] {
            // Refused at once, before the body comes.
            assert_eq!(Request::read(post(body).as_bytes()), Received::Bad);
        }
        whole(&(post(room) + &"x".repeat(room)));
    }

    #[test]
    fn what_is_no_text_is_refused() {
        let header = b"GET / HTTP/1.1\r\nCookie: \xFF\r\n\r\n";
        let body = b"POST / HTTP/1.1\r\nContent-Length: 3\r\n\r\na=\xFF";
        for bytes in [&header[..], &body[..]] {
            assert_eq!(Request::read(bytes), Received::Bad);
        }
    }

    #[test]
    fn an_answer_says_how_long_it_is() {
        let body = Vec::from([Cow::Borrowed("zażółć"), Cow::Borrowed("!")]);
        let head = Response::new(Status::Ok, HTML, body)
            .with("Cache-Control: no-store")
            .head();
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n") && head.contains("Content-Length: 11\r\n"));
        assert!(head.ends_with("Cache-Control: no-store\r\n\r\n"));
    }
}
