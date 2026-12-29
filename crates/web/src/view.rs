//! The 3D model of the guide on a canvas. Parts stand, or come in from one side.

use std::collections::HashMap;
use std::io::Read as _;
use std::sync::Arc;

use dragon_bridge_scene::{Orbit, SoftBox, room};
use regex_lite::Regex;
use threers::ToneMapping;
use threers::core::ObjectKind;
use threers::loaders::{GltfLoader, gltf_add_to_scene};
use threers::prelude::*;
use threers::renderer::Renderer;
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::HtmlCanvasElement;

use crate::names::parts_of;
use crate::steps::{Stage, Way};

/// How long the parts need to their place, in milliseconds.
const DURATION: f64 = 900.0;
const NEW: u32 = 0xffb52e;

pub struct Shown {
    pub stage: Stage,
    pub view: Option<Way>,
    pub through: Option<Regex>,
}

/// The least and the greatest corner.
type Bounds = [Vector3; 2];

struct Part {
    name: String,
    /// Equal pieces in it.
    copies: u32,
    id: ObjectId,
    place: Vector3,
    meshes: Vec<(ObjectId, Arc<Material>)>,
    bounds: Bounds,
}

/// What moves until its time is over.
struct Flight {
    begin: f64,
    from: Orbit,
    to: Orbit,
    parts: Vec<(ObjectId, Vector3, Vector3)>,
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
    /// The middle and the radius of what the reader should see, and from where.
    focus: (Vector3, f32, Way),
    pub orbit: Orbit,
    /// Turned by hand: a new size of the window keeps the view.
    pub free: bool,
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

/// WebGPU, else WebGL 2.
async fn gpu(
    canvas: &HtmlCanvasElement,
) -> Result<(wgpu::Surface<'static>, wgpu::Adapter), JsValue> {
    let instance = |backends| {
        let mut wanted = wgpu::InstanceDescriptor::new_without_display_handle();
        wanted.backends = backends;
        wgpu::Instance::new(wanted)
    };
    let on = || wgpu::SurfaceTarget::Canvas(canvas.clone());
    // A canvas keeps its first kind of context for ever: WebGPU is asked before it gets the canvas.
    let web = instance(wgpu::Backends::BROWSER_WEBGPU);
    if let Ok(adapter) = web.request_adapter(&Default::default()).await {
        return Ok((web.create_surface(on()).map_err(text)?, adapter));
    }
    let gl = instance(wgpu::Backends::GL);
    let surface = gl.create_surface(on()).map_err(text)?;
    let wanted = wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..Default::default()
    };
    let adapter = gl.request_adapter(&wanted).await.map_err(text)?;
    Ok((surface, adapter))
}

fn join(a: Option<Bounds>, b: Bounds) -> Bounds {
    let Some([low, high]) = a else { return b };
    [
        Vector3::new(low.x.min(b[0].x), low.y.min(b[0].y), low.z.min(b[0].z)),
        Vector3::new(high.x.max(b[1].x), high.y.max(b[1].y), high.z.max(b[1].z)),
    ]
}

fn sphere([low, high]: Bounds) -> (Vector3, f32) {
    ((low + high) * 0.5, (high - low).length() / 2.0)
}

fn lit_scene() -> Scene {
    let mut scene = Scene::new();
    scene.background_alpha = 0.0;
    scene.environment = Some(room::<64>(
        &[
            SoftBox::new([0.0, 5.0, 2.0], [8.0, 4.0], 0xffffff, 1.6),
            SoftBox::new([-5.0, 1.0, 1.0], [3.0, 6.0], 0xffffff, 0.9),
            SoftBox::new([5.0, 1.0, -1.0], [3.0, 6.0], 0xffffff, 0.7),
        ],
        0,
    ));
    scene.add_light(HemisphereLight::new(
        Color::from_hex(0xeaf2ff),
        Color::from_hex(0x59606e),
        0.75,
    ));
    for (at, light) in [([-300.0, 600.0, 350.0], 1.7), ([400.0, 200.0, -300.0], 0.7)] {
        let way = (Vector3::new(at[0], at[1], at[2]) * -1.0).normalize();
        scene
            .add_light(DirectionalLight::new(Color::from_hex(0xffffff), light).with_direction(way));
    }
    scene
}

impl View {
    pub async fn open(canvas: HtmlCanvasElement, url: &str, whole: bool) -> Result<Self, JsValue> {
        let glb = fetch(url).await?;
        let model = GltfLoader::parse_glb(&glb).map_err(text)?;
        let names = parts_of(&glb).ok_or("the model has no parts")?;
        drop(glb);
        let mut scene = lit_scene();
        let added = gltf_add_to_scene(&mut scene, model);
        scene.update_world();
        let parts = parts(&scene, &added, names)?;

        let (surface, adapter) = gpu(&canvas).await?;
        let asked = wgpu::DeviceDescriptor {
            required_features: threers::gpu::renderer_features(&adapter),
            // The least that WebGL 2 promises is too little for the lit materials.
            required_limits: adapter.limits(),
            ..Default::default()
        };
        let (device, queue) = adapter.request_device(&asked).await.map_err(text)?;
        let (device, queue) = (Arc::new(device), Arc::new(queue));
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: format.unwrap_or(caps.formats[0]),
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps
                .alpha_modes
                .iter()
                .copied()
                .find(|m| *m == wgpu::CompositeAlphaMode::PreMultiplied)
                .unwrap_or(caps.alpha_modes[0]),
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Srgb,
        };
        let mut renderer = Renderer::new_lazy(device.clone(), queue, config.format, 1, 1);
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
            focus: (Vector3::ZERO, 1.0, [0.0; 3]),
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

    /// The parts, each with how many equal pieces it holds.
    pub fn nodes(&self) -> Vec<(String, u32)> {
        self.parts
            .iter()
            .map(|p| (p.name.clone(), p.copies))
            .collect()
    }

    fn size(&self) -> (f32, f32) {
        (self.config.width as f32, self.config.height as f32)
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
        let size = (
            side(self.canvas.client_width()),
            side(self.canvas.client_height()),
        );
        if size == (self.config.width, self.config.height) {
            return;
        }
        (self.config.width, self.config.height) = size;
        self.canvas.set_width(size.0);
        self.canvas.set_height(size.1);
        self.surface.configure(&self.device, &self.config);
        self.renderer.resize(size.0, size.1);
        let end = self.framed();
        match &mut self.flight {
            Some(flight) => flight.to = end,
            None if !self.free => self.orbit = end,
            None => {}
        }
    }

    /// The whole focus in the picture.
    fn framed(&self) -> Orbit {
        let (target, radius, way) = self.focus;
        let (w, h) = self.size();
        let away = turned(way).normalize() * Orbit::distance(radius * 1.12, w, h);
        Orbit {
            eye: target + away,
            target,
        }
    }

    pub fn show(&mut self, shown: &Shown, now: f64) {
        let mut looks = Looks::default();
        let (mut all, mut fresh) = (None, None);
        let mut moving = Vec::new();
        for p in &self.parts {
            let way = shown.stage.coming.get(&p.name).copied();
            let visible = way.is_some() || shown.stage.standing.contains(&p.name);
            if let Some(node) = self.scene.get_mut(p.id) {
                node.visible = visible;
                node.position = p.place;
            }
            if !visible {
                continue;
            }
            let through = shown.through.as_ref();
            let clear = way.is_none() && through.is_some_and(|t| t.is_match(&p.name));
            for (id, plain) in &p.meshes {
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
                        plain.clone()
                    };
                }
            }
            all = Some(join(all, p.bounds));
            if let Some([x, y, z]) = way {
                fresh = Some(join(fresh, p.bounds));
                moving.push((p.id, p.place, Vector3::new(x, y, z)));
            }
        }
        let Some(all) = all else { return };
        // Look at the new parts with some of the work round them.
        let (centre, radius) = sphere(fresh.filter(|_| !self.whole).unwrap_or(all));
        let radius = (radius * 1.35).max(62.0).min(sphere(all).1);
        self.focus = (centre, radius, shown.view.unwrap_or([-0.75, -1.0, 0.8]));
        self.free = false;
        let window = web_sys::window();
        let still = window.is_some_and(|w| {
            let query = w.match_media("(prefers-reduced-motion: reduce)");
            let calm = query.ok().flatten().is_some_and(|m| m.matches());
            calm || w.document().is_some_and(|d| d.hidden())
        });
        self.flight = Some(Flight {
            begin: if still { now - DURATION } else { now },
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
            for (id, place, way) in &flight.parts {
                if let Some(node) = self.scene.get_mut(*id) {
                    node.position = *place + *way * (1.0 - eased);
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
        let (w, h) = self.size();
        let camera = self.orbit.camera(w, h);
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
            _ => {
                self.surface.configure(&self.device, &self.config);
                moves = true;
            }
        }
        moves
    }

    /// The part at a point of the picture, 0 to 1 from the top left.
    pub fn pick(&mut self, x: f32, y: f32) -> Option<String> {
        self.scene.update_world();
        let (w, h) = self.size();
        let camera = self.orbit.camera(w, h);
        let mut ray = Raycaster::new(Vector3::ZERO, Vector3::UP, camera.near, camera.far);
        ray.set_from_camera(Vector2::new(x * 2.0 - 1.0, 1.0 - y * 2.0), &camera);
        let hits = ray.intersect_object(&self.scene.arena, self.scene.root, true);
        hits.iter().find_map(|hit| {
            let holds = |p: &&Part| p.meshes.iter().any(|(id, _)| *id == hit.object);
            let part = self.parts.iter().find(holds)?;
            let seen = self.scene.arena.nodes.get(part.id)?.visible;
            seen.then(|| part.name.clone())
        })
    }
}

/// Changed materials, one for all parts that shared the old one.
#[derive(Default)]
struct Looks {
    made: HashMap<(*const Material, bool), Arc<Material>>,
}

impl Looks {
    fn changed(
        &mut self,
        plain: &Arc<Material>,
        new: bool,
        change: impl FnOnce(&mut StandardMaterial),
    ) -> Arc<Material> {
        let made = self.made.entry((Arc::as_ptr(plain), new));
        made.or_insert_with(|| match plain.as_ref() {
            Material::Standard(old) => {
                let mut m = old.clone();
                change(&mut m);
                Arc::new(m.into())
            }
            _ => plain.clone(),
        })
        .clone()
    }

    fn fresh(&mut self, plain: &Arc<Material>) -> Arc<Material> {
        self.changed(plain, true, |m| {
            m.emissive = Color::from_hex(NEW);
            m.emissive_intensity = 0.32;
        })
    }

    fn clear(&mut self, plain: &Arc<Material>) -> Arc<Material> {
        self.changed(plain, false, |m| {
            m.transparent = Some(true);
            m.opacity = 0.16;
        })
    }
}

/// The parts are the children of the node "desk".
fn parts(
    scene: &Scene,
    added: &[ObjectId],
    names: Vec<(String, u32)>,
) -> Result<Vec<Part>, JsValue> {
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
    let part = |(id, (name, copies)): (&ObjectId, (String, u32))| {
        let node = nodes.get(*id)?;
        let (mut meshes, mut bounds, mut below) = (Vec::new(), None, vec![*id]);
        while let Some(id) = below.pop() {
            let Some(n) = nodes.get(id) else { continue };
            below.extend(&n.children);
            let ObjectKind::Mesh(mesh) = &n.kind else {
                continue;
            };
            meshes.push((id, mesh.material.clone()));
            let b = mesh.geometry.bounding_box_cached();
            for i in 0..8 {
                let side = |bit: u8, low: f32, high: f32| if i & bit == 0 { low } else { high };
                let corner = Vector3::new(
                    side(1, b.min.x, b.max.x),
                    side(2, b.min.y, b.max.y),
                    side(4, b.min.z, b.max.z),
                );
                let at = corner.apply_matrix4(&n.matrix_world);
                bounds = Some(join(bounds, [at, at]));
            }
        }
        Some(Part {
            name,
            copies,
            id: *id,
            place: node.position,
            meshes,
            bounds: bounds?,
        })
    };
    Ok(children.iter().zip(names).filter_map(part).collect())
}
