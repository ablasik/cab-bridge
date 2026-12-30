//! Draws the desk in a cab at night for the head of the website:
//!
//! `cargo run --release -p dragon-bridge-scene --example hero -- out.png screen.rgba`
//!
//! The second file has the pixels of the screen, 480 × 320 as RGBA. A test of the app paints that page:
//! `PICTURES=folder cargo test -p dragon-bridge-app every_face`, then lcd-driving.png.

use std::sync::Arc;

use dragon_bridge_scene::threers::prelude::Vector3;
use dragon_bridge_scene::threers::renderer::HeadlessRenderer;
use dragon_bridge_scene::threers::renderer::readback::texture_bytes;
use dragon_bridge_scene::{Backdrop, Desk, Light, Orbit, Painter, Pose, Rgb, Room, threers};

const DARK: Rgb = Rgb::hex(dragon_bridge_brand::CAB);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (w, h) = (2880, 1440);
    let out = std::env::args().nth(1).ok_or("a file name")?;
    let screen = std::env::args().nth(2).ok_or("the pixels of the screen")?;
    let light = |button, color| Light { button, color };
    let mut desk = Desk::lit_by(Room::Night)?;
    desk.set_backdrop(Backdrop {
        background: DARK,
        floor: DARK,
    });
    desk.set_pose(&Pose {
        levers: [-24.0, 8.0],
        lights: vec![
            light(63, Rgb::WHITE),
            light(6, Rgb::hex(0xff_b5_2e)),
            light(38, Rgb::hex(0x5f_e6_9a)),
        ],
        ..Default::default()
    });
    desk.set_screen(std::fs::read(screen)?);
    let hr = HeadlessRenderer::builder().size(w, h).build()?;
    let mut painter = Painter::new(Arc::clone(hr.device()), Arc::clone(hr.queue()), [w, h]);
    let orbit = Orbit {
        eye: Vector3::new(-176.0, 190.0, 412.0),
        target: Vector3::new(22.0, 99.0, -20.0),
    };
    let camera = orbit.camera(w as f32, h as f32);
    painter.draw(&mut desk, &camera);
    let rgba = texture_bytes(hr.device(), hr.queue(), &painter.picture().texture);
    std::fs::write(out, threers::encode_png(w, h, &rgba))?;
    Ok(())
}
