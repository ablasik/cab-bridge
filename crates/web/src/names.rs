//! What a part of the 3D model is called in the parts list.

use std::sync::LazyLock;

use crate::data::PARTS;
use crate::text::Pattern;

pub(crate) static BOUGHT: LazyLock<Vec<(Pattern, &str)>> = LazyLock::new(|| {
    let bodies = PARTS.bodies.iter();
    bodies
        .map(|body| {
            (
                Pattern::new(&format!("^({})", body.start.trim())),
                body.part.as_str(),
            )
        })
        .collect()
});
pub(crate) static OWN: LazyLock<Vec<(Pattern, &str)>> = LazyLock::new(|| {
    [
        ("Main board$", "Board main"),
        ("Pico 2 W$", "Raspberry Pi Pico 2 W"),
        ("Panel board$", "Board panel"),
        ("Knob board$", "Board knobs"),
        ("Lever board$", "Board lever"),
        ("Direction board$", "Board lid"),
        ("Motor 17HS", "Motor with encoder 17HS15-1504-ME1K"),
        ("Motor shaft$", "Motor shaft"),
        ("(?i)legend", "Letters"),
        ("GQ16 (body|ring)$", "Button ONPOW GQ16, 16 mm"),
        ("GQ16 nut$", "Nut of a button"),
        ("LCD", "Display Waveshare 29318, 3.5 inch"),
        ("Encoder .*(nut|washer)$", "Nut and washer of an encoder"),
        ("Encoder", "Encoder Bourns PEC11R"),
        ("Ribbon display", "Ribbon cable to display and knobs"),
        ("Ribbon (left|right)", "Ribbon cable to a lever module"),
        ("Control housing$", "Control housing"),
        ("Ballast box, only if needed$", "Ballast box"),
    ]
    .map(|(key, name)| (Pattern::new(key), name))
    .into()
});

/// A part of the model or of the parts list with how many equal pieces of it there are, such as six feet.
#[derive(Clone, Debug, PartialEq)]
pub struct Pieces {
    pub name: String,
    pub count: u32,
}

/// The parts of the model, the children of its node "desk".
/// Read from the JSON of the file, because threers takes spaces and slashes out of the names.
pub fn parts_of(tree: &serde_json::Value) -> Option<Vec<Pieces>> {
    let nodes = tree["nodes"].as_array()?;
    let desk = nodes.iter().find(|n| n["name"] == "desk")?;
    let part = |child: &serde_json::Value| {
        let node = nodes.get(usize::try_from(child.as_u64()?).ok()?)?;
        let count = node["extras"]["n"].as_u64().unwrap_or(1);
        Some(Pieces {
            name: node["name"].as_str()?.to_string(),
            count: u32::try_from(count).ok()?,
        })
    };
    desk["children"].as_array()?.iter().map(part).collect()
}

pub fn name_of(node: &str) -> &str {
    if let Some((_, own)) = OWN.iter().find(|(key, _)| key.is_match(node)) {
        return own;
    }
    for piece in node.rsplit('/') {
        if let Some((_, bought)) = BOUGHT.iter().find(|(key, _)| key.is_match(piece)) {
            return bought;
        }
    }
    let last = node.rsplit('/').next().unwrap_or(node);
    match last.rsplit_once(':') {
        Some((name, n)) if n.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => last,
    }
}

/// Whether a node is only the ring, the glass or the pins of a part: that one is counted by its body.
fn is_detail(node: &str) -> bool {
    let lower = node.to_lowercase();
    let glass = lower.contains("lcd ") && !lower.contains("lcd 3.5 pcb");
    glass
        || lower.contains("legend")
        || lower.ends_with("gq16 ring")
        || lower.ends_with("motor shaft")
}

/// What these parts of the model are in the parts list, in the order they come.
pub fn counted<'a>(nodes: impl Iterator<Item = &'a Pieces>) -> Vec<Pieces> {
    let mut out: Vec<Pieces> = Vec::new();
    for Pieces { name: node, count } in nodes.filter(|n| !is_detail(&n.name)) {
        let name = name_of(node);
        match out.iter_mut().find(|p| p.name == name) {
            Some(known) => known.count += count,
            None => out.push(Pieces {
                name: name.into(),
                count: *count,
            }),
        }
    }
    out
}
