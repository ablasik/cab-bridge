//! JSON Schemas of the files the commands read, from the types that read them: hardware/platform/cad/input/schema/,
//! hardware/platform/schema/ and crates/firmware/art/schema/. An editor offers and checks the fields with them.

use std::path::PathBuf;

use schemars::{Schema, schema_for};

use crate::boards::list;
use crate::{Done, Error, art, cad, root};

/// An input file and what may stand in it.
struct Input {
    file: PathBuf,
    schema: Schema,
}

fn all() -> Vec<Input> {
    let folder = root().join("hardware/platform/cad/input");
    let mut all: Vec<_> = cad::schemas()
        .into_iter()
        .map(|i| Input {
            file: folder.join(format!("{}.json", i.command)),
            schema: i.schema,
        })
        .collect();
    all.push(Input {
        file: root().join("crates/firmware/art/art.json"),
        schema: schema_for!(art::Art),
    });
    all.push(Input {
        file: root().join(list::FILE),
        schema: schema_for!(list::List),
    });
    all
}

/// Where the schema of an input file lies.
fn beside(input: &std::path::Path) -> Result<PathBuf, Error> {
    let (folder, name) = input.parent().zip(input.file_name()).ok_or("no folder")?;
    Ok(folder.join("schema").join(name))
}

pub fn write(check: bool) -> Done {
    let mut old = vec![];
    for Input {
        file: input,
        mut schema,
    } in all()
    {
        // Not the name of the type in the code.
        let title = input.file_stem().unwrap_or_default().to_string_lossy();
        schema.insert("title".into(), title.into());
        let file = beside(&input)?;
        let text = serde_json::to_string_pretty(&schema)? + "\n";
        if std::fs::read_to_string(&file).is_ok_and(|have| have == text) {
            continue;
        }
        old.push(file.display().to_string());
        if !check {
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&file, text)?;
        }
    }
    match (check, old.is_empty()) {
        (_, true) => println!("the schemas are up to date"),
        (false, false) => println!("written: {}", old.join(", ")),
        (true, false) => {
            return Err(format!("run cargo tool schema, old: {}", old.join(", ")).into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_input_names_its_schema_and_every_schema_is_new() {
        write(true).unwrap();
        for Input { file: input, .. } in all() {
            let text = std::fs::read_to_string(&input).unwrap();
            let file: serde_json::Value = serde_json::from_str(&text).unwrap();
            let name = input.file_name().unwrap().to_str().unwrap();
            assert_eq!(file["$schema"], format!("schema/{name}"), "{name}");
        }
    }

    #[test]
    fn no_input_lacks_a_schema() {
        let folder = root().join("hardware/platform/cad/input");
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let known = all().iter().any(|i| i.file == path);
            assert!(path.is_dir() || known, "{}", path.display());
        }
    }
}
