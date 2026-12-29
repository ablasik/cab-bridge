//! The public desk must show the current prints of the boards. Works without SolidCraft.
#![expect(clippy::unwrap_used, clippy::panic, reason = "a test")]

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde_json::Value;
use zip::ZipArchive;

type Design = ZipArchive<File>;

fn open(path: &Path) -> (Design, Value) {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut design = ZipArchive::new(file).unwrap();
    let document = serde_json::from_slice(&read(&mut design, "document.json")).unwrap();
    (design, document)
}

fn read(design: &mut Design, name: &str) -> Vec<u8> {
    let mut data = vec![];
    let mut entry = design.by_name(name).unwrap();
    entry.read_to_end(&mut data).unwrap();
    data
}

/// The pictures that are shown, by the id of their canvas.
fn prints(design: &mut Design, document: &Value) -> BTreeMap<u64, Vec<u8>> {
    let canvases = document["canvases"].as_array().unwrap();
    let shown = canvases.iter().filter(|c| c["visible"] == true);
    shown
        .map(|c| {
            let picture = read(design, c["image_blob"].as_str().unwrap());
            (c["id"].as_u64().unwrap(), picture)
        })
        .collect()
}

#[test]
fn the_public_desk_shows_the_prints_of_the_part_files() {
    let platform = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../hardware/platform");
    let (mut desk, model) = open(&platform.join("dragonbridge-desk-public.sc"));
    let hidden = model["visibility"]["hidden_folders"].as_array();
    assert!(!hidden.is_some_and(|h| h.iter().any(|f| f == "c0/canvases")));
    let images = prints(&mut desk, &model);
    let links = model["links"].as_object().unwrap();
    for name in [
        "main-board",
        "lever-board",
        "panel-board",
        "button-board",
        "knob-board",
        "pico-2-w",
    ] {
        let path = format!("part-files/{name}.sc");
        let link = links.values().find(|l| l["path"] == path.as_str()).unwrap();
        // Pairs: the canvas in the part file, the same one in the desk.
        let pairs = link["canvases"].as_array().unwrap();
        let (mut part, document) = open(&platform.join(&path));
        let sides = prints(&mut part, &document);
        assert_eq!((sides.len(), pairs.len()), (2, 2), "{name}");
        for pair in pairs {
            let (from, to) = (pair[0].as_u64().unwrap(), pair[1].as_u64().unwrap());
            // Not assert_eq: it would print megabytes.
            assert!(
                images[&to] == sides[&from],
                "{name} canvas {from} is stale, publish the desk again"
            );
        }
    }
}
