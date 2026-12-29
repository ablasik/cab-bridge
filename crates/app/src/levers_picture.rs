//! The lever of the desk in the position of the real one, for a controller that is not the desk.

use egui::{Color32, Mesh, Rect, TextureHandle, TextureOptions, Ui, pos2, vec2};

use crate::readout::frame_at;
use dragon_bridge_ui::Palette;

macro_rules! frames {
    ($($name:literal)*) => {
        &[$(include_bytes!(concat!("../assets/levers/", $name, ".webp")).as_slice()),*]
    };
}

/// From full brake to full throttle.
const DRIVE: &[&[u8]] = frames!(
    "lever00" "lever01" "lever02" "lever03" "lever04" "lever05" "lever06" "lever07" "lever08"
    "lever09" "lever10" "lever11" "lever12" "lever13" "lever14" "lever15" "lever16"
);
/// The six positions of the train brake, from released to emergency.
const BRAKE: &[&[u8]] = frames!("brake0" "brake1" "brake2" "brake3" "brake4" "brake5");

/// Decoded once, when it is first shown.
#[derive(Default)]
pub struct Frames(std::collections::HashMap<Frame, TextureHandle>);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Frame {
    two_ends: bool,
    at: usize,
    /// Without a reading.
    gray: bool,
}

impl Frames {
    fn get(&mut self, ui: &Ui, frame: Frame) -> &TextureHandle {
        self.0.entry(frame).or_insert_with(|| {
            let Frame { two_ends, at, gray } = frame;
            let frames = if two_ends { BRAKE } else { DRIVE };
            // A frame that is not there cannot be read either, and is said below.
            let bytes = frames.get(at).copied().unwrap_or_default();
            let mut picture = image::load_from_memory(bytes).unwrap_or_else(|e| {
                tracing::error!(cause = %e, "A picture of the lever cannot be read");
                image::DynamicImage::new_rgba8(1, 1)
            });
            if gray {
                picture = picture.grayscale();
            }
            let picture = picture.to_rgba8();
            let size = [picture.width() as usize, picture.height() as usize];
            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw());
            let name = format!("lever-{two_ends}-{at}-{gray}");
            ui.ctx().load_texture(name, pixels, TextureOptions::LINEAR)
        })
    }

    /// Over the whole free space. `raw` is -1 without a reading.
    pub fn show(&mut self, ui: &Ui, two_ends: bool, raw: i32) {
        let space = ui.max_rect();
        // The fade reaches beyond the picture, never beyond the stage.
        let painter = ui.painter().with_clip_rect(space.intersect(ui.clip_rect()));
        let stage = Palette::get().stage;
        painter.rect_filled(space, 0.0, stage);
        let side = (space.width().min(space.height()) * 0.96).min(640.0);
        let at = Rect::from_center_size(space.center(), vec2(side, side));
        let frames = if two_ends { BRAKE } else { DRIVE }.len();
        let gray = raw < 0;
        let texture = self.get(
            ui,
            Frame {
                two_ends,
                at: frame_at(raw, frames),
                gray,
            },
        );
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = Color32::WHITE.gamma_multiply(if gray { 0.6 } else { 1.0 });
        painter.image(texture.id(), at, uv, tint);
        painter.add(fade(at, stage));
    }
}

/// The white of the photo runs into the stage: clear up to 78 % of the radius.
fn fade(at: Rect, stage: Color32) -> Mesh {
    const STEPS: u32 = 64;
    let mut mesh = Mesh::default();
    // The outer ring lies beyond the corners.
    for (radius, color) in [(0.78, Color32::TRANSPARENT), (1.0, stage), (1.5, stage)] {
        for i in 0..STEPS {
            let (sin, cos) = (i as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos();
            let p = at.center() + vec2(cos, sin) * radius * at.width() / 2.0;
            mesh.colored_vertex(p, color);
        }
    }
    for ring in 0..2 {
        for i in 0..STEPS {
            let (a, b) = (ring * STEPS + i, ring * STEPS + (i + 1) % STEPS);
            mesh.add_triangle(a, b, a + STEPS);
            mesh.add_triangle(b, b + STEPS, a + STEPS);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_frame_decodes() {
        for bytes in super::DRIVE.iter().chain(super::BRAKE) {
            image::load_from_memory(bytes).unwrap();
        }
    }
}
