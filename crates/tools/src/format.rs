//! One form for the Markdown of the repository, as `cargo fmt` gives it to the code.

use std::fs;
use std::path::PathBuf;

use dprint_plugin_markdown::configuration::{Configuration, ConfigurationBuilder, TextWrap};
use dprint_plugin_markdown::{ArenaPool, format_text};

use crate::{Done, Error, command, root, run};

/// Where documents are. A test of the website sees to it that there are none elsewhere.
const FOLDERS: [&str; 3] = ["", "docs", ".github"];

/// Formats every document.
pub fn write() -> Done {
    for path in documents()? {
        if let Some(text) = formatted(&path)? {
            fs::write(&path, text)?;
            println!("formatted {}", path.display());
        }
    }
    Ok(())
}

/// Only looks whether every document is formatted.
pub fn check() -> Done {
    let mut wrong = Vec::new();
    for path in documents()? {
        if formatted(&path)?.is_some() {
            wrong.push(path.display().to_string());
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "not formatted, run `cargo tool format`: {}",
            wrong.join(", ")
        )
        .into())
    }
}

/// Formats the documents of the next commit, for .githooks/pre-commit. One that is staged only in part stays as it is:
/// the rest of its changes must not get into the commit.
pub fn staged() -> Done {
    let names = |args: &str| -> Result<Vec<PathBuf>, Error> {
        let out = command("git").args(args.split(' ')).output()?;
        if !out.status.success() {
            return Err(format!("git {args} ended with {}", out.status).into());
        }
        let names = String::from_utf8(out.stdout)?;
        let names = names.split('\0').filter(|name| !name.is_empty());
        Ok(names.map(|name| root().join(name)).collect())
    };
    let staged = names("diff --cached --name-only --diff-filter=d -z")?;
    let open = names("diff --name-only -z")?;
    for path in documents()? {
        if !staged.contains(&path) || open.contains(&path) {
            continue;
        }
        if let Some(text) = formatted(&path)? {
            fs::write(&path, text)?;
            run(command("git").arg("add").arg("--").arg(&path))?;
        }
    }
    Ok(())
}

fn documents() -> Result<Vec<PathBuf>, Error> {
    let mut all = Vec::new();
    for folder in FOLDERS {
        for file in fs::read_dir(root().join(folder))? {
            let path = file?.path();
            let kind = path.extension().and_then(|kind| kind.to_str());
            // Notes such as AGENTS.local.md are not in git.
            let local = path.with_extension("").extension() == Some("local".as_ref());
            if matches!(kind, Some("md" | "mdx")) && !local {
                all.push(path);
            }
        }
    }
    all.sort();
    Ok(all)
}

/// Nothing when it is right already.
fn formatted(path: &PathBuf) -> Result<Option<String>, Error> {
    let text = fs::read_to_string(path)?;
    in_form(&text).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn in_form(text: &str) -> Result<Option<String>, Error> {
    let done = format_text(text, &rules(), &ArenaPool::default(), |_, _, _| Ok(None));
    done.map_err(|e| e.to_string().into())
}

/// Long lines stay as they were written.
fn rules() -> Configuration {
    let mut rules = ConfigurationBuilder::new();
    rules.text_wrap(TextWrap::Maintain).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_gets_even_columns_and_the_parts_of_a_chapter_stay() {
        let text = "# A\n\n| a | long |\n|-|-|\n| some words | b |\n\n<Table name=\"faults\" />\n";
        let right = "# A\n\n| a          | long |\n| ---------- | ---- |\n| some words | b    |\n\n<Table name=\"faults\" />\n";
        assert_eq!(in_form(text).unwrap().as_deref(), Some(right));
        assert_eq!(in_form(right).unwrap(), None);
    }

    #[test]
    fn the_documents_are_found_without_the_local_notes() {
        let all = documents().unwrap();
        assert!(all.contains(&root().join("README.md")));
        assert!(all.contains(&root().join("docs/7-software.mdx")));
        assert!(!all.iter().any(|p| p.to_string_lossy().contains(".local.")));
    }
}
