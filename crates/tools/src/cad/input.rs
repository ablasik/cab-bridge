//! What the commands work on: one JSON file for each, hardware/platform/cad/input/COMMAND.json, see docs/6-design.mdx.
//! The code knows how a cable is drawn, the file says which cables there are.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::solidcraft::platform;
use crate::Error;

/// Where the files are, and the file given for the command in place of its own.
#[derive(Default)]
pub struct Inputs {
    own: Option<Own>,
}

struct Own {
    command: String,
    file: PathBuf,
}

/// The arguments of a command, without the `--input` file.
pub struct Taken {
    pub inputs: Inputs,
    pub rest: Vec<String>,
}

impl Inputs {
    /// Takes `--input FILE` out of the arguments of a command.
    pub fn take(command: &str, args: &[String]) -> Result<Taken, Error> {
        let mut rest = args.to_vec();
        let Some(at) = rest.iter().position(|a| a == "--input") else {
            let inputs = Self::default();
            return Ok(Taken { inputs, rest });
        };
        if at + 1 >= rest.len() {
            return Err("--input needs a file".into());
        }
        let file = PathBuf::from(rest.remove(at + 1));
        rest.remove(at);
        let command = command.to_owned();
        let inputs = Self {
            own: Some(Own { command, file }),
        };
        Ok(Taken { inputs, rest })
    }

    /// A misspelt field is an error that names the file and the line.
    pub fn read<T: DeserializeOwned>(&self, name: &str) -> Result<T, Error> {
        self.read_in(&platform().join("cad/input"), name)
    }

    /// The same for a file that lies elsewhere.
    pub fn read_in<T: DeserializeOwned>(&self, folder: &Path, name: &str) -> Result<T, Error> {
        let usual = || folder.join(format!("{name}.json"));
        let own = self.own.as_ref().filter(|o| o.command == name);
        parse(&own.map_or_else(usual, |o| o.file.clone()))
    }
}

/// What all commands share, desk.json.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Desk {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    /// Files beside the folder cad/.
    model: PathBuf,
    public: PathBuf,
    pub(super) project: String,
    pub(super) author: String,
    pub(super) email: String,
    pub(super) license: String,
    /// What it is, in one line.
    pub(super) description: String,
    /// Joints that turn a lever.
    pub(super) levers: Vec<String>,
    /// Component with the levers that are drawn but not in this desk.
    #[serde(rename = "not_in_desk")]
    pub(super) left_out: String,
    /// Beginning of the names of what is cut off before use.
    pub(super) aids: String,
    /// Bodies that mirror another one and look like it.
    pub(super) mirrored: BTreeMap<String, String>,
}

impl Desk {
    /// The whole desk.
    pub fn model(&self) -> PathBuf {
        platform().join(&self.model)
    }

    /// The model that may be passed on.
    pub fn public(&self) -> PathBuf {
        platform().join(&self.public)
    }

    /// The body whose material a body has: that of its first copy, or of the one it mirrors.
    pub fn source<'a>(&'a self, body: &'a str) -> &'a str {
        let first = body.split(" (").next().unwrap_or(body);
        self.mirrored.get(body).map_or(first, String::as_str)
    }

    /// As the model names its author.
    pub fn signature(&self) -> String {
        format!("{} <{}>", self.author, self.email)
    }
}

fn parse<T: DeserializeOwned>(file: &Path) -> Result<T, Error> {
    let text = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", file.display()).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_of_the_command_can_be_another_one() {
        let args = ["display", "--input", "x.json", "lid"].map(String::from);
        let Taken { inputs, rest } = Inputs::take("cables", &args).unwrap();
        assert_eq!(rest, ["display", "lid"]);
        let said = inputs.read::<u8>("cables").unwrap_err().to_string();
        assert!(said.starts_with("x.json: "), "{said}");
        assert!(Inputs::take("cables", &["--input".to_owned()]).is_err());
    }
}
