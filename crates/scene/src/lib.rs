//! The 3D desk: model, lights, camera and picking. It knows no window and no protocol.

pub mod glb;
mod painter;
mod studio;
mod surfaces;

use std::collections::HashMap;
use std::io::Read as _;
use std::sync::Arc;

use threers::core::ObjectKind;
use threers::loaders::{GltfLoader, GltfScene, gltf_add_to_scene};
use threers::prelude::*;

pub use painter::Painter;
pub use studio::{Room, SoftBox, room};
pub use threers;

const MODEL: &[u8] = include_bytes!("../assets/desk.glb.gz");

/// Why the model cannot be shown.
#[derive(Debug, thiserror::Error)]
pub enum SceneError {
    #[error("the model cannot be unpacked")]
    Unpack(#[source] std::io::Error),
    #[error("the model is cut short")]
    Cut,
    #[error("the model is no binary glTF 2.0")]
    Foreign,
    #[error("the description of the model is broken")]
    Description(#[source] serde_json::Error),
    #[error("the model cannot be read")]
    Gltf(#[source] threers::loaders::GltfError),
    #[error("odd part {name}")]
    OddPart {
        name: String,
        source: std::num::ParseIntError,
    },
    #[error("the model has no {0} of the screen")]
    NoScreen(&'static str),
    #[error("the model has no pivot for {0}")]
    NoPivot(String),
}

/// A colour of the picture, as a screen takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const WHITE: Self = Self::hex(0xff_ff_ff);

    /// Written as 0xrrggbb.
    pub const fn hex(hex: u32) -> Self {
        let [_, r, g, b] = hex.to_be_bytes();
        Self { r, g, b }
    }
}

impl From<Rgb> for Color {
    fn from(Rgb { r, g, b }: Rgb) -> Self {
        Self::from_hex(u32::from_be_bytes([0, r, g, b]))
    }
}

/// The levers of the desk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Side {
    /// The drive lever on the left.
    #[default]
    Drive,
    /// The train brake on the right.
    Brake,
}

impl Side {
    pub const ALL: [Self; 2] = [Self::Drive, Self::Brake];

    /// Its place in a pair of values, the drive lever first.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Its value of a pair that has the drive lever first.
    pub fn of<T: Copy>(self, [drive, brake]: [T; 2]) -> T {
        match self {
            Self::Drive => drive,
            Self::Brake => brake,
        }
    }

    pub fn of_mut<T>(self, [drive, brake]: &mut [T; 2]) -> &mut T {
        match self {
            Self::Drive => drive,
            Self::Brake => brake,
        }
    }
}

/// The knobs of the desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    Lights,
    Menu,
}

impl Knob {
    /// Its value of a pair that has the lights first.
    pub fn of<T: Copy>(self, [lights, menu]: [T; 2]) -> T {
        match self {
            Self::Lights => lights,
            Self::Menu => menu,
        }
    }

    pub fn of_mut<T>(self, [lights, menu]: &mut [T; 2]) -> &mut T {
        match self {
            Self::Lights => lights,
            Self::Menu => menu,
        }
    }
}

/// A glowing ring round a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Light {
    pub button: u8,
    pub color: Rgb,
}

/// Where the movable parts stand.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    /// The levers by [`Side`], in degrees. 0 is upright.
    pub levers: [f32; 2],
    /// Clicks of the knobs, by [`Knob`].
    pub turns: [i32; 2],
    pub knobs_pressed: [bool; 2],
    /// Numbers of the pressed buttons.
    pub pressed: Vec<u8>,
    pub lights: Vec<Light>,
    /// Numbers of the scale plates in the panels of the levers, by [`Side`]. An unknown one leaves the pocket empty.
    pub plates: [Option<String>; 2],
}

/// What the pointer hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Lever(Side),
    Knob(Knob),
    Button(u8),
    Screen,
}

/// Behind and under the desk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Backdrop {
    pub background: Rgb,
    pub floor: Rgb,
}

/// The part of a button that goes down.
struct Cap {
    button: u8,
    id: ObjectId,
    /// The way it goes, as a unit vector.
    axis: Vector3,
}

/// The part of a button that glows.
struct Ring {
    button: u8,
    id: ObjectId,
    /// Its material without the light.
    dark: Arc<Material>,
}

pub struct Desk {
    scene: Scene,
    levers: [ObjectId; 2],
    knobs: [ObjectId; 2],
    plates: Vec<Plate>,
    caps: Vec<Cap>,
    rings: Vec<Ring>,
    parts: HashMap<ObjectId, Part>,
    pose: Pose,
    floor: ObjectId,
    glass: ObjectId,
    /// What the glass shows.
    lcd: Texture,
}

/// The pixels of the screen.
pub const SCREEN: [u32; 2] = [480, 320];

/// The axle of the levers, in the model.
const AXLE: Vector3 = Vector3 {
    x: 0.0,
    y: -16.0,
    z: 0.0,
};
/// The screen and the knobs lean back by this angle.
const LEAN: f32 = 57.0;

impl Desk {
    /// # Errors
    ///
    /// Fails when the built-in model cannot be unpacked or read, or lacks a part that moves or the screen.
    pub fn new() -> Result<Self, SceneError> {
        Self::lit_by(Room::Studio)
    }

    /// # Errors
    ///
    /// Like [`Self::new`].
    pub fn lit_by(room: Room) -> Result<Self, SceneError> {
        let mut glb = Vec::new();
        flate2::read::GzDecoder::new(MODEL)
            .read_to_end(&mut glb)
            .map_err(SceneError::Unpack)?;
        let mut model = GltfLoader::parse_glb(&glb).map_err(SceneError::Gltf)?;
        // The pivots and the glass of the screen, which the CAD export wrote beside the scene.
        let written = glb::json(&glb)?;
        let extras = written
            .pointer("/scenes/0/extras")
            .ok_or(SceneError::NoScreen("description"))?;
        let pivots = extras
            .get("pivots")
            .ok_or_else(|| SceneError::NoPivot("any part".into()))?;
        surfaces::finish(&mut model.arena);

        let mut scene = Scene::new();
        scene.background = Color::from_hex(0xcf_d2_d6);
        let floor = studio::build(&mut scene, room);
        // The model has z up, the scene y.
        let mut turned = Object3D::group();
        turned.rotate_x(-std::f32::consts::FRAC_PI_2);
        let turned = scene.add(turned);
        let levers = std::array::from_fn(|_| {
            let mut axle = Object3D::group();
            axle.position = AXLE;
            scene.add_to(turned, axle)
        });
        let Movable {
            knobs,
            plates,
            caps,
            rings,
            mut parts,
        } = assemble(&mut scene, model, turned, levers, pivots)?;
        let size = |key: &'static str| {
            let value = extras
                .get(key)
                .and_then(serde_json::Value::as_f64)
                .map(narrow);
            value.ok_or(SceneError::NoScreen(key))
        };
        let [wide, high] = SCREEN;
        let lcd = Texture::new(
            wide,
            high,
            TextureFormat::Rgba8UnormSrgb,
            [0, 0, 0, 255].repeat((wide * high) as usize),
        );
        let plane = PlaneGeometry::new(size("width")?, size("height")?);
        let mut glass = Object3D::mesh(Mesh::new(plane, glass_material(&lcd)));
        glass.position = pivot(extras, "lcd")?;
        glass.rotate_x(LEAN.to_radians());
        let glass = scene.add_to(turned, glass);
        parts.insert(glass, Part::Screen);
        Ok(Self {
            scene,
            levers,
            knobs,
            plates,
            caps,
            rings,
            parts,
            pose: Pose::default(),
            floor,
            glass,
            lcd,
        })
    }

    /// Moves the parts. Returns whether anything changed.
    pub fn set_pose(&mut self, pose: &Pose) -> bool {
        if self.pose == *pose {
            return false;
        }
        let x = Vector3::new(1.0, 0.0, 0.0);
        for (id, angle) in self.levers.into_iter().zip(pose.levers) {
            if let Some(axle) = self.scene.get_mut(id) {
                axle.set_rotation_from_axis_angle(x, angle.to_radians());
            }
        }
        let knobs = self.knobs.into_iter().zip(pose.turns);
        for ((id, turns), pressed) in knobs.zip(pose.knobs_pressed) {
            if let Some(knob) = self.scene.get_mut(id) {
                let angle = -turns as f32 * std::f32::consts::PI / 12.0;
                knob.set_rotation_from_axis_angle(Vector3::new(0.0, 0.0, 1.0), angle);
                knob.position.z = if pressed { -TRAVEL } else { 0.0 };
            }
        }
        for Plate { side, number, id } in &self.plates {
            if let Some(plate) = self.scene.get_mut(*id) {
                let [drive, brake] = &pose.plates;
                plate.visible = side.of([drive, brake]).as_ref() == Some(number);
            }
        }
        for Cap { button, id, axis } in &self.caps {
            if let Some(cap) = self.scene.get_mut(*id) {
                let pressed = pose.pressed.contains(button);
                cap.position = *axis * if pressed { -TRAVEL } else { 0.0 };
            }
        }
        for Ring { button, id, dark } in &self.rings {
            let light = pose.lights.iter().find(|l| l.button == *button);
            let material = match (light, dark.as_ref()) {
                (Some(light), Material::Standard(plain)) => {
                    let mut lit = plain.clone();
                    lit.emissive = light.color.into();
                    lit.emissive_intensity = 2.2;
                    Arc::new(lit.into())
                }
                _ => Arc::clone(dark),
            };
            if let Some(ObjectKind::Mesh(mesh)) = self.scene.get_mut(*id).map(|n| &mut n.kind) {
                mesh.material = material;
            }
        }
        self.pose = pose.clone();
        true
    }

    /// Whether a lamp is on.
    fn lit(&self) -> bool {
        !self.pose.lights.is_empty()
    }

    /// New pixels for the screen, RGBA from the top left, [`SCREEN`] of them.
    pub fn set_screen(&mut self, rgba: Vec<u8>) {
        if !self.lcd.replace_rgba_bytes(rgba) {
            return;
        }
        let material = glass_material(&self.lcd);
        if let Some(ObjectKind::Mesh(mesh)) = self.scene.get_mut(self.glass).map(|n| &mut n.kind) {
            mesh.material = Arc::new(material);
        }
    }

    pub fn set_backdrop(&mut self, backdrop: Backdrop) {
        self.scene.background = backdrop.background.into();
        if let Some(ObjectKind::Mesh(mesh)) = self.scene.get_mut(self.floor).map(|n| &mut n.kind)
            && let Material::Basic(old) = mesh.material.as_ref()
        {
            let mut new = old.clone();
            new.color = backdrop.floor.into();
            mesh.material = Arc::new(new.into());
        }
    }

    /// The movable part at a point of the picture, -1 to 1 with y up.
    pub fn pick(&mut self, x: f32, y: f32, camera: &PerspectiveCamera) -> Option<Part> {
        self.scene.update_world();
        let mut ray = Raycaster::new(Vector3::ZERO, Vector3::UP, camera.near, camera.far);
        ray.set_from_camera(Vector2::new(x, y), camera);
        ray.intersect_object(&self.scene.arena, self.scene.root, true)
            .first()
            .and_then(|hit| self.parts.get(&hit.object).copied())
    }
}

/// The parts that move or light up.
struct Movable {
    knobs: [ObjectId; 2],
    plates: Vec<Plate>,
    caps: Vec<Cap>,
    rings: Vec<Ring>,
    parts: HashMap<ObjectId, Part>,
}

/// A mesh of a scale plate: its body, or its letters of one colour.
struct Plate {
    side: Side,
    number: String,
    id: ObjectId,
}

/// The knob that a mesh of the model belongs to.
fn knob(name: &str) -> Knob {
    if name == "menu" {
        Knob::Menu
    } else {
        Knob::Lights
    }
}

/// Puts the parts of the model into the scene, each on what it turns with.
fn assemble(
    scene: &mut Scene,
    model: GltfScene,
    turned: ObjectId,
    levers: [ObjectId; 2],
    pivots: &serde_json::Value,
) -> Result<Movable, SceneError> {
    let mut knobs = [turned; 2];
    let (mut caps, mut rings, mut parts) = (Vec::new(), Vec::new(), HashMap::new());
    let (mut dots, mut plates) = (Vec::new(), Vec::new());
    for id in gltf_add_to_scene(scene, model) {
        let Some(node) = scene.get_mut(id) else {
            continue;
        };
        let name = node.name.clone();
        let (kind, number) = name.split_once('_').unwrap_or((&name, ""));
        node.cast_shadow = !matches!(kind, "ink" | "red" | "lamp" | "dot");
        node.receive_shadow = true;
        let mut parent = turned;
        match kind {
            "drive" | "brake" => {
                let side = if kind == "drive" {
                    Side::Drive
                } else {
                    Side::Brake
                };
                node.position = AXLE * -1.0;
                parent = side.of(levers);
                parts.insert(id, Part::Lever(side));
            }
            "knob" => {
                let knob = knob(number);
                let mut seat = Object3D::group();
                seat.position = pivot(pivots, &name)?;
                seat.rotate_x(LEAN.to_radians());
                parent = scene.add_to(turned, seat);
                *knob.of_mut(&mut knobs) = id;
                parts.insert(id, Part::Knob(knob));
            }
            "drivePlate" | "brakePlate" => {
                let side = if kind == "drivePlate" {
                    Side::Drive
                } else {
                    Side::Brake
                };
                // Hidden until a pose asks for it.
                node.visible = false;
                let number = number.split('_').next().unwrap_or(number).to_owned();
                plates.push(Plate { side, number, id });
            }
            // Turns and goes down with its knob, which may come later.
            "dot" => {
                dots.push((id, knob(number)));
                continue;
            }
            "cap" | "lamp" => {
                let button = number.parse().map_err(|source| SceneError::OddPart {
                    name: name.clone(),
                    source,
                })?;
                parts.insert(id, Part::Button(button));
                if kind == "cap" {
                    let axis = pivot(pivots, &name)?;
                    caps.push(Cap { button, id, axis });
                } else if let ObjectKind::Mesh(mesh) = &node.kind {
                    let dark = Arc::clone(&mesh.material);
                    rings.push(Ring { button, id, dark });
                }
            }
            _ => {}
        }
        scene.arena.add_child(parent, id);
    }
    for (id, knob) in dots {
        scene.arena.add_child(knob.of(knobs), id);
        parts.insert(id, Part::Knob(knob));
    }
    Ok(Movable {
        knobs,
        plates,
        caps,
        rings,
        parts,
    })
}

/// The picture as it is, no light falls on it.
fn glass_material(lcd: &Texture) -> Material {
    let map = Some(Arc::new(lcd.clone()));
    BasicMaterial {
        map,
        ..Default::default()
    }
    .into()
}

/// How far a button or knob goes down, in millimetres.
const TRAVEL: f32 = 0.65;

/// A length of the model, which is drawn with 32-bit floats.
#[expect(clippy::cast_possible_truncation, reason = "as described")]
fn narrow(v: f64) -> f32 {
    v as f32
}

fn pivot(pivots: &serde_json::Value, name: &str) -> Result<Vector3, SceneError> {
    let place = pivots.get(name);
    let at = |i: usize| place?.get(i)?.as_f64().map(narrow);
    match (at(0), at(1), at(2)) {
        (Some(x), Some(y), Some(z)) => Ok(Vector3::new(x, y, z)),
        _ => Err(SceneError::NoPivot(name.into())),
    }
}

/// The views of the desk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shot {
    #[default]
    Perspective,
    Front,
    Overhead,
    DriveLever,
    TrainBrake,
    Buttons,
    Screen,
}

/// What the camera sees from top to bottom, in degrees.
const FIELD: f32 = 27.0;

/// A camera that turns round a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub eye: Vector3,
    pub target: Vector3,
}

impl Orbit {
    /// The desk fills the picture in any window, so a narrow one steps back.
    pub fn new(shot: Shot, width: f32, height: f32) -> Self {
        let tall = height / width;
        let away = |x: f32, y: f32, z: f32, distance: f32, fit: f32| {
            Vector3::new(x, y, z).normalize() * (distance * (fit * tall).max(1.0))
        };
        let middle = Vector3::new(125.6, 21.0, 10.0);
        let (target, offset) = match shot {
            Shot::Perspective => (middle, away(0.59, 0.82, 1.0, 948.0, 1.37)),
            Shot::Front => (middle, away(0.0, 0.35, 1.0, 740.0, 1.32)),
            Shot::Overhead => (middle, away(0.0, 1.0, 0.001, 735.0, 1.32)),
            Shot::DriveLever => (
                Vector3::new(0.0, 76.0, 15.0),
                away(-0.74, 0.54, 1.0, 396.0, 1.16),
            ),
            Shot::TrainBrake => (
                Vector3::new(251.2, 76.0, 15.0),
                away(0.74, 0.54, 1.0, 396.0, 1.16),
            ),
            Shot::Buttons => (
                Vector3::new(125.6, 36.0, 2.0),
                away(0.0, 1.0, 0.24, 563.0, 1.47),
            ),
            Shot::Screen => (
                Vector3::new(112.6, 69.1, -83.4),
                away(0.0, 0.545, 0.839, 194.0, 1.32),
            ),
        };
        Self {
            eye: target + offset,
            target,
        }
    }

    /// Turns by angles in radians. It never goes under the table.
    pub fn turn(&mut self, round: f32, up: f32) {
        self.turn_down_to(0.49 * std::f32::consts::PI, round, up);
    }

    /// Turns by angles in radians, down to `lowest`, the angle from straight above.
    pub fn turn_down_to(&mut self, lowest: f32, round: f32, up: f32) {
        let offset = self.eye - self.target;
        let distance = offset.length();
        let around = offset.x.atan2(offset.z) + round;
        let down = ((offset.y / distance).clamp(-1.0, 1.0).acos() + up).clamp(0.001, lowest);
        let flat = distance * down.sin();
        self.eye = self.target
            + Vector3::new(
                flat * around.sin(),
                distance * down.cos(),
                flat * around.cos(),
            );
    }

    pub fn zoom(&mut self, factor: f32) {
        let offset = self.eye - self.target;
        let distance = offset.length();
        self.eye = self.target + offset * ((distance * factor).clamp(90.0, 1800.0) / distance);
    }

    /// Moves the picture by parts of its height.
    pub fn pan(&mut self, right: f32, up: f32) {
        let offset = self.eye - self.target;
        let tall = 2.0 * offset.length() * (FIELD.to_radians() / 2.0).tan();
        let ahead = offset.normalize() * -1.0;
        let side = ahead.cross(Vector3::new(0.0, 1.0, 0.0)).normalize();
        let by = (side * right + side.cross(ahead) * up) * -tall;
        self.eye = self.eye + by;
        self.target = self.target + by;
    }

    /// How far a camera stands to have a ball in its picture.
    pub fn distance(radius: f32, width: f32, height: f32) -> f32 {
        radius / (FIELD.to_radians() / 2.0).sin() / (width / height).min(1.0)
    }

    /// Part of the way to another view, 0 to 1.
    #[must_use]
    pub fn towards(&self, end: &Self, part: f32) -> Self {
        let mix = |a: Vector3, b: Vector3| a + (b - a) * part;
        Self {
            eye: mix(self.eye, end.eye),
            target: mix(self.target, end.target),
        }
    }

    /// Where a point of the scene is in the picture, from 0 to 1 from the top left. None behind the camera.
    pub fn project(&self, point: [f32; 3], width: f32, height: f32) -> Option<[f32; 2]> {
        let ahead = (self.target - self.eye).normalize();
        let right = ahead.cross(Vector3::new(0.0, 1.0, 0.0)).normalize();
        let up = right.cross(ahead);
        let to = Vector3::new(point[0], point[1], point[2]) - self.eye;
        let depth = to.dot(ahead);
        let tall = depth * (FIELD.to_radians() / 2.0).tan();
        let part = |along: f32, half: f32| along / half * 0.5 + 0.5;
        (depth > 0.0).then(|| {
            [
                part(to.dot(right), tall * width / height),
                part(-to.dot(up), tall),
            ]
        })
    }

    pub fn camera(&self, width: f32, height: f32) -> PerspectiveCamera {
        let mut camera = PerspectiveCamera::new(FIELD, width / height, 3.0, 5000.0);
        camera.position = self.eye;
        camera.look_at(self.target);
        camera
    }
}

/// Shares one changed material among the meshes that shared the old one.
pub(crate) type Shared = HashMap<*const Material, Arc<Material>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_keeps_its_distance_and_stays_above_the_table() {
        let mut orbit = Orbit::new(Shot::Perspective, 16.0, 10.0);
        let distance = |o: &Orbit| (o.eye - o.target).length();
        let before = distance(&orbit);
        orbit.turn(1.0, 9.0);
        assert!((distance(&orbit) - before).abs() < 0.1 && orbit.eye.y > orbit.target.y);
        orbit.zoom(0.001);
        assert!((distance(&orbit) - 90.0).abs() < 0.1);
    }

    #[test]
    fn a_projected_point_is_where_the_pointer_finds_its_part() {
        let mut desk = Desk::new().unwrap();
        let orbit = Orbit::new(Shot::Perspective, 1600.0, 1000.0);
        let camera = orbit.camera(1600.0, 1000.0);
        let mut at = |point| {
            let [x, y] = orbit.project(point, 1600.0, 1000.0).unwrap();
            desk.pick(x * 2.0 - 1.0, 1.0 - y * 2.0, &camera)
        };
        assert_eq!(at([112.6, 69.1, -83.4]), Some(Part::Screen));
        assert_eq!(at([251.0, 114.0, 16.0]), Some(Part::Lever(Side::Brake)));
    }

    #[test]
    fn the_model_has_every_movable_part() {
        let mut desk = Desk::new().unwrap();
        assert_eq!((desk.caps.len(), desk.rings.len()), (18, 18));
        assert_ne!(desk.knobs[0], desk.knobs[1]);
        // Each dot hangs on its own knob, so it turns and goes down with it.
        for (knob, dot) in desk.knobs.into_iter().zip(["dot_lights", "dot_menu"]) {
            let hung = desk.scene.get_mut(knob).unwrap().children.clone();
            let mut name = |id: &ObjectId| desk.scene.get_mut(*id).unwrap().name.clone();
            assert_eq!(hung.iter().map(&mut name).collect::<Vec<_>>(), [dot]);
        }
        assert!(desk.set_pose(&Pose {
            levers: [10.0, 0.0],
            ..Default::default()
        }));
        assert!(!desk.set_pose(&Pose {
            levers: [10.0, 0.0],
            ..Default::default()
        }));
    }

    /// The profiles name the plates, so a wrong number would leave a pocket empty.
    #[test]
    fn every_vehicle_has_its_plates_in_the_model() {
        let mut desk = Desk::new().unwrap();
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../profiles");
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if !path.to_string_lossy().ends_with("-desk.json") {
                continue;
            }
            let profile: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            let plate = |lever| profile["axes"][lever]["plate"].as_str().map(str::to_owned);
            let plates = [plate(0), plate(1)];
            desk.set_pose(&Pose {
                plates: plates.clone(),
                ..Default::default()
            });
            for (side, wanted) in [Side::Drive, Side::Brake].into_iter().zip(plates) {
                let seen: std::collections::BTreeSet<_> = desk
                    .plates
                    .iter()
                    .filter(|p| p.side == side && desk.scene.get(p.id).unwrap().visible)
                    .map(|p| Some(p.number.clone()))
                    .collect();
                assert_eq!(seen, [wanted].into(), "{}", path.display());
            }
        }
    }

    #[test]
    fn the_pointer_finds_the_brake_and_misses_the_floor() {
        let mut desk = Desk::new().unwrap();
        let camera = Orbit::new(Shot::Perspective, 1600.0, 1000.0).camera(1600.0, 1000.0);
        let mut at = |x: f32, y: f32| desk.pick(x / 800.0 - 1.0, 1.0 - y / 500.0, &camera);
        assert_eq!(at(1062.0, 420.0), Some(Part::Lever(Side::Brake)));
        assert_eq!(at(560.0, 340.0), Some(Part::Lever(Side::Drive)));
        assert_eq!(at(790.0, 531.0), Some(Part::Button(10)));
        assert_eq!(at(100.0, 100.0), None);
    }

    #[test]
    fn the_glass_takes_a_picture_and_the_pointer_finds_it() {
        let mut desk = Desk::new().unwrap();
        desk.set_screen(vec![200; (SCREEN[0] * SCREEN[1] * 4) as usize]);
        assert_eq!(desk.lcd.upload_seq, 1);
        desk.set_screen(vec![0; 4]);
        assert_eq!(desk.lcd.upload_seq, 1);
        let camera = Orbit::new(Shot::Screen, 1600.0, 1000.0).camera(1600.0, 1000.0);
        assert_eq!(desk.pick(0.0, 0.0, &camera), Some(Part::Screen));
    }
}
