//! Draws the desk into a PNG: `cargo run --release -p dragon-bridge-scene --example picture -- out.png`

use dragon_bridge_scene::{Desk, Orbit, Pose, Shot, composer, threers};
use threers::renderer::HeadlessRenderer;

fn main() {
    let (w, h) = (1600, 1000);
    let out = std::env::args().nth(1).expect("a file name");
    let start = std::time::Instant::now();
    let mut desk = Desk::new().unwrap();
    desk.set_pose(&Pose {
        levers: [0.0, -44.3],
        lights: vec![(63, 0xffffff), (6, 0xffda35)],
        ..Default::default()
    });
    eprintln!("model and light {:?}", start.elapsed());
    let mut hr = HeadlessRenderer::builder().size(w, h).build().unwrap();
    let mut chain = composer(w, h);
    let camera = Orbit::new(Shot::Perspective, w as f32, h as f32).camera(w as f32, h as f32);
    for _ in 0..3 {
        let start = std::time::Instant::now();
        let rgba = hr.compose(&mut chain, &mut desk.scene, &camera);
        eprintln!("frame {:?}", start.elapsed());
        std::fs::write(&out, threers::encode_png(w, h, &rgba)).unwrap();
    }
}
