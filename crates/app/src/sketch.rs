//! Sketches of the vehicles from the side, drawn for this project.

use cab_bridge_ui::Palette;
use egui::{Image, Rect, Ui};

/// How wide a sketch is for a height of one.
pub const RATIO: f32 = 216.0 / 56.0;

/// The sketch that a profile names. None for a vehicle that nobody drew.
fn find(name: &str) -> Option<&'static str> {
    Some(match name {
        "br285" => include_str!("../vehicles/br285.svg"),
        "cd163" => include_str!("../vehicles/cd163.svg"),
        "dragon" => include_str!("../vehicles/dragon.svg"),
        "ed250" => include_str!("../vehicles/ed250.svg"),
        "elf" => include_str!("../vehicles/elf.svg"),
        "en57" => include_str!("../vehicles/en57.svg"),
        "ep08" => include_str!("../vehicles/ep08.svg"),
        "et22" => include_str!("../vehicles/et22.svg"),
        "eu07" => include_str!("../vehicles/eu07.svg"),
        "impuls" => include_str!("../vehicles/impuls.svg"),
        "traxx" => include_str!("../vehicles/traxx.svg"),
        _ => return None,
    })
}

pub fn exists(name: Option<&str>) -> bool {
    name.and_then(find).is_some()
}

/// Draws it, with the outline in the colour of the text. Without a sketch it leaves the place empty.
pub fn paint(ui: &Ui, rect: Rect, name: Option<&str>) {
    let Some((name, svg)) = name.and_then(|n| Some((n, find(n)?))) else {
        return;
    };
    let [r, g, b, _] = Palette::get().ink.to_array();
    let hex = format!("{r:02x}{g:02x}{b:02x}");
    let svg = svg.replace("currentColor", &format!("#{hex}"));
    let uri = format!("bytes://vehicle-{name}-{hex}.svg");
    Image::from_bytes(uri, svg.into_bytes()).paint_at(ui, rect);
}

#[cfg(test)]
mod tests {
    use cab_bridge::models::ControllerProfile;
    use resvg::usvg;

    use super::*;

    /// The profiles name the sketches, so a wrong name would leave the place empty.
    #[test]
    fn every_vehicle_has_its_sketch() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../profiles");
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            // The games are in a folder among them, and the template is no vehicle.
            if path.is_dir() || path.ends_with("_template.json") {
                continue;
            }
            let profile: ControllerProfile =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            let name = profile
                .picture
                .unwrap_or_else(|| panic!("no sketch in {}", path.display()));
            let svg = find(&name).unwrap_or_else(|| panic!("{name} of {}", path.display()));
            let size = usvg::Tree::from_str(svg, &usvg::Options::default())
                .unwrap()
                .size();
            assert!(
                (size.width() / size.height() - RATIO).abs() < 0.01,
                "{name}"
            );
        }
    }
}
