//! The light round the desk: a dark room with four soft boxes, a key light and the floor.

use std::sync::Arc;

use threers::extras::PmremGenerator;
use threers::prelude::*;
use threers::textures::CubeTexture;

use crate::Rgb;

/// A soft box of the room. It faces the centre.
pub struct SoftBox {
    at: Vector3,
    size: [f32; 2],
    light: [f32; 3],
}

impl SoftBox {
    pub fn new(at: [f32; 3], size: [f32; 2], color: Rgb, intensity: f32) -> Self {
        let c = Color::from(color);
        Self {
            at: Vector3::new(at[0], at[1], at[2]),
            size,
            light: [c.r * intensity, c.g * intensity, c.b * intensity],
        }
    }
}

fn soft_boxes() -> [SoftBox; 4] {
    let soft = SoftBox::new;
    [
        soft([0.0, 5.0, -2.0], [10.0, 4.0], Rgb::WHITE, 1.35),
        soft([-5.0, 2.0, 1.0], [3.0, 7.0], Rgb::hex(0xf9_fa_fb), 3.3),
        soft([5.0, 3.0, -2.0], [2.0, 6.0], Rgb::WHITE, 3.6),
        soft([0.0, 1.0, 5.0], [7.0, 1.0], Rgb::WHITE, 1.65),
    ]
}

fn radiance(boxes: &[SoftBox], wall: [f32; 3], dir: Vector3) -> [f32; 3] {
    let mut nearest = f32::INFINITY;
    let mut light = wall;
    for b in boxes {
        let facing = b.at.normalize();
        let slope = dir.dot(facing);
        if slope <= 1e-6 {
            continue;
        }
        let t = b.at.length() / slope;
        if t >= nearest {
            continue;
        }
        let right = Vector3::new(0.0, 1.0, 0.0).cross(facing).normalize();
        let up = facing.cross(right);
        let hit = dir * t - b.at;
        if hit.dot(right).abs() <= b.size[0] / 2.0 && hit.dot(up).abs() <= b.size[1] / 2.0 {
            nearest = t;
            light = b.light;
        }
    }
    light
}

/// The light the desk stands in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Room {
    /// A bright studio, for work.
    #[default]
    Studio,
    /// A cab at night: a window behind the desk and the lamps.
    Night,
}

/// The room of the desk as image light.
fn environment(light: Room) -> Arc<CubeTexture> {
    match light {
        Room::Studio => room::<256>(&soft_boxes(), Rgb::hex(0x39_3f_4e)),
        Room::Night => {
            let boxes = [
                // The window, and what comes in from the side.
                SoftBox::new([0.0, 3.0, -5.0], [14.0, 2.4], Rgb::hex(0xdf_e8_f5), 2.9),
                SoftBox::new([-5.0, 2.2, 0.5], [2.0, 5.0], Rgb::hex(0xff_ee_d8), 3.0),
                SoftBox::new([5.0, 2.6, -1.0], [1.4, 5.0], Rgb::hex(0xdf_e8_f5), 3.4),
            ];
            room::<256>(&boxes, Rgb::hex(0x15_16_19))
        }
    }
}

/// A room as image light, `N` pixels a side. Cube maps are stored mirrored in x.
pub fn room<const N: u32>(boxes: &[SoftBox], wall: Rgb) -> Arc<CubeTexture> {
    let c = Color::from(wall);
    let wall = [c.r, c.g, c.b];
    let faces = std::array::from_fn(|face| {
        let mut texels = Vec::with_capacity((N * N * 4) as usize);
        for y in 0..N {
            for x in 0..N {
                let s = (x as f32 + 0.5) / N as f32 * 2.0 - 1.0;
                let t = (y as f32 + 0.5) / N as f32 * 2.0 - 1.0;
                let (dx, dy, dz) = match face {
                    0 => (1.0, -t, -s),
                    1 => (-1.0, -t, s),
                    2 => (s, 1.0, t),
                    3 => (s, -1.0, -t),
                    4 => (s, -t, 1.0),
                    _ => (-s, -t, -1.0),
                };
                let [r, g, b] = radiance(boxes, wall, Vector3::new(-dx, dy, dz));
                texels.extend([r, g, b, 1.0]);
            }
        }
        texels
    });
    Arc::new(PmremGenerator::generate_pmrem(
        &CubeTexture::new_f32(N, faces),
        N,
    ))
}

fn directional(at: [f32; 3], color: Rgb, intensity: f32) -> DirectionalLight {
    let at = Vector3::new(at[0], at[1], at[2]);
    DirectionalLight::new(Color::from(color), intensity).with_direction((at * -1.0).normalize())
}

/// Brightness of the floor: a soft sweep with a contact patch under the desk.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "colours of a small picture"
)]
fn falloff() -> Texture {
    const N: usize = 512;
    let mut texels = Vec::with_capacity(N * N * 4);
    for i in 0..N * N {
        let x = ((i % N) as f32 - N as f32 / 2.0) / N as f32 * 1400.0;
        let z = ((i / N) as f32 - N as f32 / 2.0) / N as f32 * 1400.0;
        let r = (x / 380.0).powi(2) + (z / 290.0).powi(2);
        let footprint = (x.abs() - 152.0).max(0.0).powi(2) + (z.abs() - 100.0).max(0.0).powi(2);
        let c = (231.0 + 24.0 * (-r).exp() - 155.0 * (-footprint / 720.0).exp()) as u8;
        texels.extend([c, c, c, 255]);
    }
    let mut t = Texture::new(N as u32, N as u32, TextureFormat::Rgba8Unorm, texels);
    t.flip_y = false;
    t.repeat = Vector2::new(8.0, 8.0);
    t.offset = Vector2::new(-3.5, -3.5);
    t
}

/// Lights and floor of the picture. Returns the floor, whose colour follows the theme.
pub fn build(scene: &mut Scene, light: Room) -> ObjectId {
    let night = light == Room::Night;
    scene.environment = Some(environment(light));
    scene.add_light(HemisphereLight::new(
        Color::from_hex(0xe1_ec_ff),
        Color::from_hex(0xaa_b3_bf),
        if night { 0.05 } else { 0.5 },
    ));
    scene.add_light(directional(
        [400.0, 300.0, -450.0],
        Rgb::hex(0xce_e1_ff),
        if night { 0.9 } else { 0.55 },
    ));
    let mut key = directional(
        [-300.0, 680.0, 235.0],
        Rgb::hex(0xff_fa_f4),
        if night { 0.55 } else { 1.05 },
    );
    key.cast_shadow = true;
    key.shadow.map_size = 2048;
    key.shadow.bias = -0.0002;
    key.shadow.normal_bias = 0.16;
    key.shadow.radius = 6.0;
    key.shadow.camera_size = 430.0;
    key.shadow.camera_near = 50.0;
    key.shadow.camera_far = 1600.0;
    let mut key = Object3D::light(key);
    key.position = Vector3::new(-300.0, 680.0, 235.0);
    scene.add(key);

    let mut plane = |material: BasicMaterial, y: f32| {
        let mut o = Object3D::mesh(Mesh::new(
            PlaneGeometry::new(11200.0, 11200.0),
            material.into(),
        ));
        o.position = Vector3::new(125.6, y, 10.0);
        o.rotate_x(-std::f32::consts::FRAC_PI_2);
        o.receive_shadow = true;
        scene.add(o)
    };
    let mut ground = BasicMaterial::new(Color::from_hex(0xf4_f7_fc));
    ground.map = Some(Arc::new(falloff()));
    let ground = plane(ground, -66.0);
    let mut shadow = BasicMaterial::new(Color::from_hex(0x00_00_00))
        .with_transparent(true)
        .with_opacity(0.095);
    shadow.shadow_only = true;
    plane(shadow, -65.9);
    ground
}
