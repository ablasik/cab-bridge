//! Talks to SolidCraft through its own MCP server: to the window of the app or, with a file, without it.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::Error;

const PROGRAM: &str = "/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli";

/// Seconds for the model of a desk that was just opened, about 30 in fact.
const REBUILD: u64 = 180;
/// In an answer to a command that was not carried out for that reason.
const WAITING: &str = "waiting_for_rebuild";

/// hardware/platform
pub fn platform() -> PathBuf {
    crate::root().join("hardware/platform")
}

pub struct SolidCraft {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    id: u64,
    /// Which of the open designs is meant, when it works in the window.
    document: Option<String>,
}

impl SolidCraft {
    /// Works on the saved file, without the window.
    pub fn open(file: &Path) -> Result<Self, Error> {
        if !file.is_file() {
            return Err(format!("{}: no such file", file.display()).into());
        }
        Self::start(&["--headless".as_ref(), "--in".as_ref(), file])
    }

    /// A new design without the window.
    pub fn empty() -> Result<Self, Error> {
        Self::start(&["--headless".as_ref()])
    }

    /// The desk in the window when it is open there, so that the owner sees the work, else its file.
    pub fn desk(model: &Path) -> Result<Self, Error> {
        let mut sc = Self::window()?;
        if sc.shown(model)?.is_none() {
            return Self::open(model);
        }
        sc.document = Some(model.to_string_lossy().into_owned());
        sc.wait_for_rebuild()?;
        Ok(sc)
    }

    /// The window shows a file that was just opened before it has built its model, and takes no command until then.
    fn wait_for_rebuild(&mut self) -> Result<(), Error> {
        for second in 0..REBUILD {
            let links = self.read("call_command", json!({"id": "component.links"}))?;
            if field(&links, WAITING) != true {
                return Ok(());
            }
            if second == 0 {
                println!("SolidCraft still builds the model of the open desk, waiting");
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        Err(format!("SolidCraft has not built the open desk after {REBUILD} seconds").into())
    }

    /// What the window says about the desk, when it is open there.
    pub fn shown(&mut self, model: &Path) -> Result<Option<Value>, Error> {
        let open = self.run("document.list", json!({}))?;
        let ours = |d: &&Value| std::fs::canonicalize(word(&d["path"])).is_ok_and(|p| p == model);
        let desk = list(field(&open, "documents")).iter().find(ours).cloned();
        // Without the app the program works on a design of its own.
        let picture = self.tool("screenshot", json!({"source": "window"}))?;
        let window = |c: &Value| word(&c["text"]).contains("\"source\":\"window\"");
        Ok(desk.filter(|_| picture.iter().any(window)))
    }

    /// Whether this session works in the window on a desk with changes that are not saved.
    pub fn shown_unsaved(&mut self, model: &Path) -> Result<bool, Error> {
        if self.document.is_none() {
            return Ok(false);
        }
        Ok(self
            .shown(model)?
            .is_some_and(|d| field(&d, "dirty") == true))
    }

    /// Works in the window of the app.
    pub fn window() -> Result<Self, Error> {
        Self::start(&[])
    }

    fn start(args: &[&Path]) -> Result<Self, Error> {
        let mut child = Command::new(PROGRAM)
            .args(["mcp", "--allow-path"])
            .arg(crate::root().join("hardware"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("{PROGRAM}: {e}"))?;
        let input = child.stdin.take().ok_or("no input")?;
        let output = BufReader::new(child.stdout.take().ok_or("no output")?);
        let mut new = Self {
            child,
            input,
            output,
            id: 0,
            document: None,
        };
        let client = json!({"name": "desk", "version": "1"});
        new.request(
            "initialize",
            &json!({"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": client}),
        )?;
        new.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(new)
    }

    fn send(&mut self, message: &Value) -> Result<(), Error> {
        writeln!(self.input, "{message}")?;
        Ok(self.input.flush()?)
    }

    fn request(&mut self, method: &str, params: &Value) -> Result<Value, Error> {
        self.id += 1;
        let id = self.id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let mut line = String::new();
        loop {
            line.clear();
            if self.output.read_line(&mut line)? == 0 {
                return Err(format!("SolidCraft ended during {method}").into());
            }
            let reply: Value = serde_json::from_str(&line)?;
            if field(&reply, "id") == id {
                return Ok(reply);
            }
        }
    }

    /// The parts of the answer: texts and pictures.
    pub fn tool(&mut self, name: &str, mut arguments: Value) -> Result<Vec<Value>, Error> {
        if let Some(document) = &self.document {
            set(&mut arguments, "document", json!(document));
        }
        let reply = self.request("tools/call", &json!({"name": name, "arguments": arguments}))?;
        match field(&reply, "result/content").as_array() {
            Some(content) => Ok(content.clone()),
            None => Err(format!("{name}: {reply}").into()),
        }
    }

    /// The JSON at the start of the answer; remarks may follow it.
    pub fn read(&mut self, name: &str, arguments: Value) -> Result<Value, Error> {
        let content = self.tool(name, arguments)?;
        let text: Vec<_> = content.iter().filter_map(|c| c["text"].as_str()).collect();
        first_json(&text.join("\n")).map_err(|e| format!("{name}: {e}").into())
    }

    pub fn run(&mut self, command: &str, params: Value) -> Result<Value, Error> {
        let mut call = json!({"id": command});
        set(&mut call, "params", params);
        let done = self
            .read("call_command", call)
            .map_err(|e| format!("{command}: {e}"))?;
        if field(&done, WAITING) == true {
            return Err(format!("{command}: not done, SolidCraft still builds the model").into());
        }
        Ok(done)
    }

    /// Puts the bodies of a STEP file into the design.
    pub fn insert(&mut self, file: &Path) -> Result<Value, Error> {
        let params = json!({"path": file, "flatten": true, "link": false});
        self.run("file.insert_step", params)
    }

    /// The open design may hold the levers anywhere.
    pub fn levers_to_zero(&mut self, levers: &[String]) -> Result<(), Error> {
        for joint in levers {
            self.run(
                "joint.drive",
                json!({"joint": joint, "value": 0, "quiet": true}),
            )?;
        }
        Ok(())
    }

    /// Every body by its name: `bbox`, `volume_mm3`, `closed`.
    pub fn bodies(&mut self) -> Result<Map<String, Value>, Error> {
        let all = self.read("measure", json!({"summary": true}))?;
        let bodies = field(&all, "bodies")
            .as_array()
            .ok_or("no list of bodies")?;
        let named = bodies.iter().map(|b| (word(&b["name"]), b.clone()));
        Ok(named.collect())
    }
}

impl Drop for SolidCraft {
    fn drop(&mut self) {
        // It may have ended by itself, and nobody is left to be told.
        drop(self.child.kill());
        drop(self.child.wait());
    }
}

fn first_json(text: &str) -> Result<Value, String> {
    let refused = || text.chars().take(500).collect::<String>();
    if !text.trim_start().starts_with('{') {
        return Err(refused());
    }
    let mut values = serde_json::Deserializer::from_str(text).into_iter();
    values.next().and_then(Result::ok).ok_or_else(refused)
}

/// What stands at a path such as "scale/factor", null when there is nothing.
pub fn field<'a>(value: &'a Value, path: &str) -> &'a Value {
    static NOTHING: Value = Value::Null;
    value.pointer(&format!("/{path}")).unwrap_or(&NOTHING)
}

/// Puts a field into an object.
pub fn set(object: &mut Value, key: &str, value: Value) {
    if let Some(fields) = object.as_object_mut() {
        fields.insert(key.to_owned(), value);
    }
}

/// The text of a value, empty for anything else.
pub fn word(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// Lists name a body by its name alone or as an object with a name.
pub fn body_name(value: &Value) -> String {
    word(value.get("name").unwrap_or(value))
}

pub fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remarks_after_the_answer_are_left_out_and_a_refusal_is_an_error() {
        let good = first_json("{\"a\": {\"b\": 1}}\nnote: {x}").unwrap();
        assert_eq!(good, json!({"a": {"b": 1}}));
        for bad in ["unknown command", "", "{\"a\": "] {
            assert_eq!(first_json(bad), Err(bad.to_owned()));
        }
    }
}
