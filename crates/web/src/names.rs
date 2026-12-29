//! What a part of the 3D model is called in the parts list.

use std::sync::LazyLock;

use regex_lite::Regex;

use crate::data::PARTS;

static BOUGHT: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    let bodies = PARTS.bodies.iter();
    bodies
        .map(|(key, name)| (re(&format!("^({})", key.trim())), name.as_str()))
        .collect()
});
static OWN: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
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
    .map(|(key, name)| (re(key), name))
    .into()
});

fn re(source: &str) -> Regex {
    Regex::new(source).expect("an expression of the parts list")
}

/// The parts of the model, the children of its node "desk", each with how many equal pieces it holds, such as six feet.
/// Read from the file itself, because threers takes spaces and slashes out of the names.
pub fn parts_of(glb: &[u8]) -> Option<Vec<(String, u32)>> {
    let size = u32::from_le_bytes(glb.get(12..16)?.try_into().ok()?) as usize;
    let tree: serde_json::Value = serde_json::from_slice(glb.get(20..20 + size)?).ok()?;
    let nodes = tree["nodes"].as_array()?;
    let desk = nodes.iter().find(|n| n["name"] == "desk")?;
    let part = |child: &serde_json::Value| {
        let node = nodes.get(usize::try_from(child.as_u64()?).ok()?)?;
        let copies = node["extras"]["n"].as_u64().unwrap_or(1);
        Some((
            node["name"].as_str()?.to_string(),
            u32::try_from(copies).ok()?,
        ))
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

/// Parts with their number, in the order they come. `nodes`: each with how many equal pieces it holds, such as six feet.
pub fn counted<'a>(nodes: impl Iterator<Item = (&'a str, u32)>) -> Vec<(&'a str, u32)> {
    let mut out: Vec<(&str, u32)> = Vec::new();
    for (node, copies) in nodes {
        // Counted by their body, not by ring, glass or pins.
        let lower = node.to_lowercase();
        let glass = lower.contains("lcd ") && !lower.contains("lcd 3.5 pcb");
        if glass
            || lower.contains("legend")
            || lower.ends_with("gq16 ring")
            || lower.ends_with("motor shaft")
        {
            continue;
        }
        let name = name_of(node);
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some((_, n)) => *n += copies,
            None => out.push((name, copies)),
        }
    }
    out
}
