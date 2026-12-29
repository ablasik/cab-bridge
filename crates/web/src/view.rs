//! The 3D model of the guide on a canvas. Parts stand, or come in from one side.

use std::collections::HashMap;
use std::io::Read as _;
use std::sync::Arc;

use dragon_bridge_scene::{Orbit, Rgb, SoftBox, room};
use threers::ToneMapping;
use threers::core::ObjectKind;
use threers::loaders::{GltfLoader, gltf_add_to_scene};
use threers::prelude::*;
use threers::renderer::Renderer;
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::HtmlCanvasElement;

use crate::names::{Pieces, parts_of};
use crate::steps::{Stage, Way};
use crate::text::Pattern;

/// How long the parts need to their place, in milliseconds.
const DURATION: f64 = 900.0;
/// The glow of the parts that come in.
const NEW: Rgb = Rgb::hex(0xff_b5_2e);

pub struct Shown {
    pub stage: Stage,
    pub view: Option<Way>,
    pub through: Option<Pattern>,
}

/// The box round a part.
#[derive(Clone, Copy)]
struct Bounds {
    low: Vector3,
    high: Vector3,
}

impl Bounds {
    fn point(at: Vector3) -> Self {
        Self { low: at, high: at }
    }

    /// Round both.
    fn join(self, other: Self) -> Self {
        let (a, b) = (self, other);
        Self {
            low: Vector3::new(
                a.low.x.min(b.low.x),
                a.low.y.min(b.low.y),
                a.low.z.min(b.low.z),
            ),
            high: Vector3::new(
                a.high.x.max(b.high.x),
                a.high.y.max(b.high.y),
                a.high.z.max(b.high.z),
            ),
        }
    }

    fn around(all: impl IntoIterator<Item = Self>) -> Option<Self> {
        all.into_iter().reduce(Self::join)
    }

    fn middle(self) -> Vector3 {
        (self.low + self.high) * 0.5
    }

    /// Of the ball round it.
    fn radius(self) -> f32 {
        (self.high - self.low).length() / 2.0
    }
}

/// A mesh of a part with the material it has in the model.
struct Surface {
    id: ObjectId,
    plain: Arc<Material>,
}

struct Part {
    pieces: Pieces,
    id: ObjectId,
    place: Vector3,
    meshes: Vec<Surface>,
    bounds: Bounds,
}

/// A part on its way.
struct Mover {
    id: ObjectId,
    /// Where it ends.
    place: Vector3,
    /// Where it starts, seen from there.
    away: Vector3,
}

/// What the reader should see.
struct Focus {
    middle: Vector3,
    radius: f32,
    /// The direction to look from.
    from: Way,
}

/// What moves until its time is over.
struct Flight {
    begin: f64,
    from: Orbit,
    to: Orbit,
    parts: Vec<Mover>,
}

pub struct View {
    canvas: HtmlCanvasElement,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: Arc<wgpu::Device>,
    renderer: Renderer,
    scene: Scene,
    parts: Vec<Part>,
    /// Frame all parts, not only the new ones.
    whole: bool,
    focus: Focus,
    orbit: Orbit,
    /// Turned by hand: a new size of the window keeps the view.
    free: bool,
    flight: Option<Flight>,
}

fn text(e: impl std::fmt::Debug) -> JsValue {
    JsValue::from_str(&format!("{e:?}"))
}

/// The model has z up, the scene y.
fn turned([x, y, z]: Way) -> Vector3 {
    Vector3::new(x, z, -y)
}

async fn fetch(url: &str) -> Result<Vec<u8>, JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let answer: web_sys::Response = JsFuture::from(window.fetch_with_str(url))
        .await?
        .dyn_into()?;
    if !answer.ok() {
        return Err(text(answer.status()));
    }
    let packed = js_sys::Uint8Array::new(&JsFuture::from(answer.array_buffer()?).await?).to_vec();
    // A server that knows the ending .gz lets the browser unpack the file.
    if !packed.starts_with(&[0x1f, 0x8b]) {
        return Ok(packed);
    }
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(packed.as_slice())
        .read_to_end(&mut out)
        .map_err(text)?;
    Ok(out)
}

/// The canvas as the graphics card sees it, with the card that draws on it.
struct Gpu {
    surface: wgpu::Surface<'static>,
    adapter: wgpu::Adapter,
}

/// WebGPU, else WebGL 2.
async fn gpu(canvas: &HtmlCanvasElement) -> Result<Gpu, JsValue> {
    let instance = |backends| {
        let mut wanted = wgpu::InstanceDescriptor::new_without_display_handle();
        wanted.backends = backends;
        wgpu::Instance::new(wanted)
    };
    let on = || wgpu::SurfaceTarget::Canvas(canvas.clone());
    // A canvas keeps its first kind of context for ever: WebGPU is asked before it gets the canvas.
    let web = instance(wgpu::Backends::BROWSER_WEBGPU);
    let any = wgpu::RequestAdapterOptions::default();
    if let Ok(adapter) = web.request_adapter(&any).await {
        let surface = web.create_surface(on()).map_err(text)?;
        return Ok(Gpu { surface, adapter });
    }
    let gl = instance(wgpu::Backends::GL);
    let surface = gl.create_surface(on()).map_err(text)?;
    let wanted = wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..Default::default()
    };
    let adapter = gl.request_adapter(&wanted).await.map_err(text)?;
    Ok(Gpu { surface, adapter })
}

/// Whether nothing should fly: the reader asked the system for that, or does not look.
fn still() -> bool {
    web_sys::window().is_some_and(|w| {
        let query = w.match_media("(prefers-reduced-motion: reduce)");
        let calm = query.ok().flatten().is_some_and(|m| m.matches());
        calm || w.document().is_some_and(|d| d.hidden())
    })
}

fn configuration(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
) -> Result<wgpu::SurfaceConfiguration, JsValue> {
    let caps = surface.get_capabilities(adapter);
    let srgb = caps.formats.iter().find(|f| f.is_srgb());
    let clear = caps
        .alpha_modes
        .iter()
        .find(|m| **m == wgpu::CompositeAlphaMode::PreMultiplied);
    let format = srgb.or_else(|| caps.formats.first());
    let format = *format.ok_or_else(|| text("the canvas takes no picture format"))?;
    let alpha_mode = clear.or_else(|| caps.alpha_modes.first());
    let alpha_mode = *alpha_mode.ok_or_else(|| text("the canvas takes no transparency mode"))?;
    Ok(wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: 1,
        height: 1,
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode,
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
        color_space: wgpu::SurfaceColorSpace::Srgb,
    })
}

fn lit_scene() -> Scene {
    let mut scene = Scene::new();
    scene.background_alpha = 0.0;
    scene.environment = Some(room::<64>(
        &[
            SoftBox::new([0.0, 5.0, 2.0], [8.0, 4.0], Rgb::WHITE, 1.6),
            SoftBox::new([-5.0, 1.0, 1.0], [3.0, 6.0], Rgb::WHITE, 0.9),
            SoftBox::new([5.0, 1.0, -1.0], [3.0, 6.0], Rgb::WHITE, 0.7),
        ],
        Rgb::default(),
    ));
    scene.add_light(HemisphereLight::new(
        Color::from_hex(0xea_f2_ff),
        Color::from_hex(0x59_60_6e),
        0.75,
    ));
    for (at, light) in [([-300.0, 600.0, 350.0], 1.7), ([400.0, 200.0, -300.0], 0.7)] {
        let way = (Vector3::new(at[0], at[1], at[2]) * -1.0).normalize();
        scene.add_light(
            DirectionalLight::new(Color::from_hex(0xff_ff_ff), light).with_direction(way),
        );
    }
    scene
}

impl View {
    pub async fn open(canvas: HtmlCanvasElement, url: &str, whole: bool) -> Result<Self, JsValue> {
        let glb = fetch(url).await?;
        let model = GltfLoader::parse_glb(&glb).map_err(text)?;
        let tree = dragon_bridge_scene::glb::json(&glb).map_err(text)?;
        let names = parts_of(&tree).ok_or("the model has no parts")?;
        drop(glb);
        let mut scene = lit_scene();
        let added = gltf_add_to_scene(&mut scene, model);
        scene.update_world();
        let parts = parts(&scene, &added, names)?;

        let Gpu { surface, adapter } = gpu(&canvas).await?;
        let asked = wgpu::DeviceDescriptor {
            required_features: threers::gpu::renderer_features(&adapter),
            // The least that WebGL 2 promises is too little for the lit materials.
            required_limits: adapter.limits(),
            ..Default::default()
        };
        let (device, queue) = adapter.request_device(&asked).await.map_err(text)?;
        let (device, queue) = (Arc::new(device), Arc::new(queue));
        let config = configuration(&surface, &adapter)?;
        let mut renderer = Renderer::new_lazy(Arc::clone(&device), queue, config.format, 1, 1);
        renderer.set_msaa(4);
        renderer.set_tone_mapping(ToneMapping::AcesFilmic, 1.0);
        let mut view = Self {
            canvas,
            surface,
            config,
            device,
            renderer,
            scene,
            parts,
            whole,
            focus: Focus {
                middle: Vector3::ZERO,
                radius: 1.0,
                from: [0.0; 3],
            },
            orbit: Orbit {
                eye: Vector3::new(-600.0, 700.0, 900.0),
                target: Vector3::ZERO,
            },
            free: false,
            flight: None,
        };
        view.resize();
        Ok(view)
    }

    pub fn nodes(&self) -> Vec<Pieces> {
        self.parts.iter().map(|p| p.pieces.clone()).collect()
    }

    fn size(&self) -> Size {
        Size {
            width: self.config.width as f32,
            height: self.config.height as f32,
        }
    }

    /// The camera, for the hand to move.
    pub fn orbit_mut(&mut self) -> &mut Orbit {
        &mut self.orbit
    }

    /// Takes the size of the canvas on the page.
    pub fn resize(&mut self) {
        let scale = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio().min(2.0));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "whole pixels of a page"
        )]
        let side = |points: i32| ((f64::from(points) * scale) as u32).max(1);
        let width = side(self.canvas.client_width());
        let height = side(self.canvas.client_height());
        if width == self.config.width && height == self.config.height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        self.surface.configure(&self.device, &self.config);
        self.renderer.resize(width, height);
        let end = self.framed();
        match &mut self.flight {
            Some(flight) => flight.to = end,
            None if !self.free => self.orbit = end,
            None => {}
        }
    }

    /// The whole focus in the picture.
    fn framed(&self) -> Orbit {
        let Focus {
            middle,
            radius,
            from,
        } = self.focus;
        let Size { width, height } = self.size();
        let away = turned(from).normalize() * Orbit::distance(radius * 1.12, width, height);
        Orbit {
            eye: middle + away,
            target: middle,
        }
    }

    pub fn show(&mut self, shown: &Shown, now: f64) {
        let mut looks = Looks::default();
        let (mut all, mut fresh) = (Vec::new(), Vec::new());
        let mut moving = Vec::new();
        for p in &self.parts {
            let name = &p.pieces.name;
            let way = shown.stage.coming.get(name).copied();
            let visible = way.is_some() || shown.stage.standing.contains(name);
            if let Some(node) = self.scene.get_mut(p.id) {
                node.visible = visible;
                node.position = p.place;
            }
            if !visible {
                continue;
            }
            let through = shown.through.as_ref();
            let clear = way.is_none() && through.is_some_and(|t| t.is_match(name));
            for Surface { id, plain } in &p.meshes {
                let Some(node) = self.scene.get_mut(*id) else {
                    continue;
                };
                node.render_order = i32::from(clear);
                if let ObjectKind::Mesh(mesh) = &mut node.kind {
                    mesh.material = if way.is_some() {
                        looks.fresh(plain)
                    } else if clear {
                        looks.clear(plain)
                    } else {
                        Arc::clone(plain)
                    };
                }
            }
            all.push(p.bounds);
            if let Some([x, y, z]) = way {
                fresh.push(p.bounds);
                moving.push(Mover {
                    id: p.id,
                    place: p.place,
                    away: Vector3::new(x, y, z),
                });
            }
        }
        let Some(all) = Bounds::around(all) else {
            return;
        };
        // Look at the new parts with some of the work round them.
        let seen = Bounds::around(fresh).filter(|_| !self.whole).unwrap_or(all);
        self.focus = Focus {
            middle: seen.middle(),
            radius: (seen.radius() * 1.35).max(62.0).min(all.radius()),
            from: shown.view.unwrap_or([-0.75, -1.0, 0.8]),
        };
        self.free = false;
        self.flight = Some(Flight {
            begin: if still() { now - DURATION } else { now },
            from: self.orbit,
            to: self.framed(),
            parts: moving,
        });
    }

    /// The hand takes the camera, the parts go on.
    pub fn take(&mut self) {
        self.free = true;
        if let Some(flight) = &mut self.flight {
            (flight.from, flight.to) = (self.orbit, self.orbit);
        }
    }

    /// Draws the picture. True while something moves.
    pub fn draw(&mut self, now: f64) -> bool {
        let mut moves = false;
        if let Some(flight) = &self.flight {
            #[expect(clippy::cast_possible_truncation, reason = "from 0 to 1")]
            let t = ((now - flight.begin) / DURATION).clamp(0.0, 1.0) as f32;
            let eased = 1.0 - (1.0 - t).powi(3);
            for part in &flight.parts {
                if let Some(node) = self.scene.get_mut(part.id) {
                    node.position = part.place + part.away * (1.0 - eased);
                }
            }
            if !self.free {
                self.orbit = flight.from.towards(&flight.to, eased);
            }
            moves = t < 1.0;
            if !moves {
                self.flight = None;
            }
        }
        let Size { width, height } = self.size();
        let camera = self.orbit.camera(width, height);
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                let target = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                self.renderer
                    .render(&mut self.scene, &camera, &target, false);
                self.renderer.queue_arc().present(frame);
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Outdated
            | wgpu::CurrentSurfaceTexture::Lost
            | wgpu::CurrentSurfaceTexture::Validation => {
                self.surface.configure(&self.device, &self.config);
                moves = true;
            }
        }
        moves
    }

    /// The part at a point of the picture, 0 to 1 from the top left.
    pub fn pick(&mut self, x: f32, y: f32) -> Option<String> {
        self.scene.update_world();
        let Size { width, height } = self.size();
        let camera = self.orbit.camera(width, height);
        let mut ray = Raycaster::new(Vector3::ZERO, Vector3::UP, camera.near, camera.far);
        ray.set_from_camera(Vector2::new(x * 2.0 - 1.0, 1.0 - y * 2.0), &camera);
        let hits = ray.intersect_object(&self.scene.arena, self.scene.root, true);
        hits.iter().find_map(|hit| {
            let holds = |p: &&Part| p.meshes.iter().any(|mesh| mesh.id == hit.object);
            let part = self.parts.iter().find(holds)?;
            let seen = self.scene.arena.nodes.get(part.id)?.visible;
            seen.then(|| part.pieces.name.clone())
        })
    }
}

/// Of the picture, in pixels.
#[derive(Clone, Copy)]
struct Size {
    width: f32,
    height: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Look {
    Fresh,
    Clear,
}

/// Changed materials, one for all parts that shared the old one.
#[derive(Default)]
struct Looks {
    made: HashMap<Changed, Arc<Material>>,
}

/// An old material and what was done to it.
#[derive(PartialEq, Eq, Hash)]
struct Changed {
    plain: *const Material,
    look: Look,
}

impl Looks {
    fn changed(
        &mut self,
        plain: &Arc<Material>,
        look: Look,
        change: impl FnOnce(&mut StandardMaterial),
    ) -> Arc<Material> {
        let made = self.made.entry(Changed {
            plain: Arc::as_ptr(plain),
            look,
        });
        Arc::clone(made.or_insert_with(|| {
            let Material::Standard(old) = plain.as_ref() else {
                return Arc::clone(plain);
            };
            let mut m = old.clone();
            change(&mut m);
            Arc::new(m.into())
        }))
    }

    fn fresh(&mut self, plain: &Arc<Material>) -> Arc<Material> {
        self.changed(plain, Look::Fresh, |m| {
            m.emissive = NEW.into();
            m.emissive_intensity = 0.32;
        })
    }

    fn clear(&mut self, plain: &Arc<Material>) -> Arc<Material> {
        self.changed(plain, Look::Clear, |m| {
            m.transparent = Some(true);
            m.opacity = 0.16;
        })
    }
}

/// The parts are the children of the node "desk".
fn parts(scene: &Scene, added: &[ObjectId], names: Vec<Pieces>) -> Result<Vec<Part>, JsValue> {
    let nodes = &scene.arena.nodes;
    let named = |id: &&ObjectId| nodes.get(**id).is_some_and(|n| n.name == "desk");
    let mut open: Vec<ObjectId> = added.to_vec();
    let mut desk = added.iter().find(named).copied();
    while let (None, Some(id)) = (desk, open.pop()) {
        let children = nodes.get(id).map_or(&[][..], |n| &n.children);
        desk = children.iter().find(named).copied();
        open.extend(children);
    }
    let children = desk
        .and_then(|d| nodes.get(d))
        .map_or(&[][..], |n| &n.children);
    if children.len() != names.len() {
        return Err("the model has other parts than its names".into());
    }
    let part = |(id, pieces): (&ObjectId, Pieces)| {
        let node = nodes.get(*id)?;
        let (mut meshes, mut corners, mut below) = (Vec::new(), Vec::new(), vec![*id]);
        while let Some(id) = below.pop() {
            let Some(n) = nodes.get(id) else { continue };
            below.extend(&n.children);
            let ObjectKind::Mesh(mesh) = &n.kind else {
                continue;
            };
            meshes.push(Surface {
                id,
                plain: Arc::clone(&mesh.material),
            });
            let b = mesh.geometry.bounding_box_cached();
            for i in 0..8 {
                let side = |bit: u8, low: f32, high: f32| if i & bit == 0 { low } else { high };
                let corner = Vector3::new(
                    side(1, b.min.x, b.max.x),
                    side(2, b.min.y, b.max.y),
                    side(4, b.min.z, b.max.z),
                );
                corners.push(Bounds::point(corner.apply_matrix4(&n.matrix_world)));
            }
        }
        Some(Part {
            pieces,
            id: *id,
            place: node.position,
            meshes,
            bounds: Bounds::around(corners)?,
        })
    };
    Ok(children.iter().zip(names).filter_map(part).collect())
}
