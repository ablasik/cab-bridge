//! What a part of the 3D model is called in the parts list.

use std::sync::LazyLock;

use crate::data::PARTS;
use crate::text::Pattern;

/// The part that is meant by a node whose name fits the pattern.
pub(crate) struct Naming {
    pub(crate) pattern: Pattern,
    part: &'static str,
}

impl Naming {
    fn new(source: &str, part: &'static str) -> Self {
        Self {
            pattern: Pattern::new(source),
            part,
        }
    }
}

pub(crate) static BOUGHT: LazyLock<Vec<Naming>> = LazyLock::new(|| {
    let bodies = PARTS.bodies.iter();
    bodies
        .map(|body| Naming::new(&format!("^({})", body.start.trim()), &body.part))
        .collect()
});
pub(crate) static OWN: LazyLock<Vec<Naming>> = LazyLock::new(|| {
    vec![
        Naming::new("Main board$", "Board main"),
        Naming::new("Pico 2 W$", "Raspberry Pi Pico 2 W"),
        Naming::new("Panel board$", "Board panel"),
        Naming::new("Knob board$", "Board knobs"),
        Naming::new("Lever board$", "Board lever"),
        Naming::new("Direction board$", "Board lid"),
        Naming::new("Motor 17HS", "Motor with encoder 17HS15-1504-ME1K"),
        Naming::new("Motor shaft$", "Motor shaft"),
        Naming::new("(?i)legend", "Letters"),
        Naming::new("GQ16 (body|ring)$", "Button ONPOW GQ16, 16 mm"),
        Naming::new("GQ16 nut$", "Nut of a button"),
        Naming::new("LCD", "Display Waveshare 29318, 3.5 inch"),
        Naming::new("Encoder .*(nut|washer)$", "Nut and washer of an encoder"),
        Naming::new("Encoder", "Encoder Bourns PEC11R"),
        Naming::new("Ribbon display", "Ribbon cable to display and knobs"),
        Naming::new("Ribbon (left|right)", "Ribbon cable to a lever module"),
        Naming::new("Control housing$", "Control housing"),
        Naming::new("Ballast box, only if needed$", "Ballast box"),
    ]
});

/// A part of the model or of the parts list with how many equal pieces of it there are, such as six feet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pieces {
    pub name: String,
    pub count: u32,
}

/// The parts of the model, the children of its node "desk".
/// Read from the JSON of the file, because threers takes spaces and slashes out of the names.
pub fn parts_of(tree: &serde_json::Value) -> Option<Vec<Pieces>> {
    let nodes = tree.get("nodes")?.as_array()?;
    let is_desk = |n: &&serde_json::Value| n.get("name").is_some_and(|name| name == "desk");
    let desk = nodes.iter().find(is_desk)?;
    let part = |child: &serde_json::Value| {
        let node = nodes.get(usize::try_from(child.as_u64()?).ok()?)?;
        // A part that stands once says nothing about it.
        let count = node
            .pointer("/extras/n")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1);
        Some(Pieces {
            name: node.get("name")?.as_str()?.to_owned(),
            count: u32::try_from(count).ok()?,
        })
    };
    desk.get("children")?.as_array()?.iter().map(part).collect()
}

pub fn name_of(node: &str) -> &str {
    if let Some(own) = OWN.iter().find(|n| n.pattern.is_match(node)) {
        return own.part;
    }
    for piece in node.rsplit('/') {
        if let Some(bought) = BOUGHT.iter().find(|n| n.pattern.is_match(piece)) {
            return bought.part;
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
