//! Draws the desk into a PNG: `cargo run --release -p cab-bridge-scene --example picture -- out.png`

use cab_bridge_scene::{Desk, Light, Orbit, Painter, Pose, Rgb, Shot, threers};
use std::sync::Arc;
use threers::renderer::HeadlessRenderer;
use threers::renderer::readback::texture_bytes;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (w, h) = (1600, 1000);
    let out = std::env::args().nth(1).ok_or("a file name")?;
    let start = std::time::Instant::now();
    let mut desk = Desk::new()?;
    desk.set_pose(&Pose {
        levers: [0.0, -44.3],
        plates: ["N1", "N7"].map(|n| Some(n.to_owned())),
        lights: [(63, Rgb::WHITE), (6, Rgb::hex(0xff_da_35))]
            .map(|(button, color)| Light { button, color })
            .into(),
        ..Default::default()
    });
    eprintln!("model and light {:?}", start.elapsed());
    let hr = HeadlessRenderer::builder().size(w, h).build()?;
    let (device, queue) = (hr.device(), hr.queue());
    let mut painter = Painter::new(Arc::clone(device), Arc::clone(queue), [w, h]);
    let camera = Orbit::new(Shot::Perspective, w as f32, h as f32).camera(w as f32, h as f32);
    for _ in 0..3 {
        let start = std::time::Instant::now();
        painter.draw(&mut desk, &camera);
        let rgba = texture_bytes(device, queue, &painter.picture().texture);
        eprintln!("frame {:?}", start.elapsed());
        std::fs::write(&out, threers::encode_png(w, h, &rgba))?;
    }
    Ok(())
}
