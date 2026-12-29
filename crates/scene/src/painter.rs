//! Draws the desk into a texture: the scene once with four samples a pixel, then the glow of the lamps
//! and the colours of a screen.

use std::sync::Arc;

use threers::prelude::PerspectiveCamera;
use threers::renderer::fullscreen::{self, Fbo, Load};
use threers::renderer::{RenderTarget, Renderer};
use threers::wgpu;

use crate::Desk;

/// Light, above 1 included.
const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Already encoded for the screen.
const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The glow is blurred at these many sizes, each half of the last, with these kernels.
const KERNELS: [f32; 5] = [3.0, 5.0, 7.0, 9.0, 11.0];

/// The glow is the one of `UnrealBloomPass` in three.js: strength 0.24, radius 0.3, threshold 1.12. In
/// threers it takes most of a frame, as each of its passes runs the shader of all effects.
const SHADER: &str = r"
@group(0) @binding(0) var linear: sampler;
@group(0) @binding(1) var image: texture_2d<f32>;
@group(0) @binding(2) var<uniform> blur: vec4<f32>; // the step, the kernel
@group(0) @binding(3) var glow0: texture_2d<f32>;
@group(0) @binding(4) var glow1: texture_2d<f32>;
@group(0) @binding(5) var glow2: texture_2d<f32>;
@group(0) @binding(6) var glow3: texture_2d<f32>;
@group(0) @binding(7) var glow4: texture_2d<f32>;

fn at(t: texture_2d<f32>, uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(t, linear, uv, 0.0).rgb;
}

@fragment
fn bright(in: FullscreenVertex) -> @location(0) vec4<f32> {
    let c = at(image, in.uv);
    let luminance = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    return vec4<f32>(c * smoothstep(1.12, 1.13, luminance), 1.0);
}

@fragment
fn blurred(in: FullscreenVertex) -> @location(0) vec4<f32> {
    var sum = at(image, in.uv);
    var weights = 1.0;
    for (var x = 1.0; x < blur.z; x += 1.0) {
        let weight = exp(-0.5 * x * x / (blur.z * blur.z));
        sum += weight * (at(image, in.uv + blur.xy * x) + at(image, in.uv - blur.xy * x));
        weights += 2.0 * weight;
    }
    return vec4<f32>(sum / weights, 1.0);
}

fn encoded(c: vec3<f32>) -> vec4<f32> {
    let curve = pow(c, vec3<f32>(0.41666)) * 1.055 - 0.055;
    return vec4<f32>(select(curve, c * 12.92, c <= vec3<f32>(0.0031308)), 1.0);
}

@fragment
fn dark(in: FullscreenVertex) -> @location(0) vec4<f32> {
    return encoded(at(image, in.uv));
}

@fragment
fn lit(in: FullscreenVertex) -> @location(0) vec4<f32> {
    let glow = 0.76 * at(glow0, in.uv) + 0.68 * at(glow1, in.uv) + 0.6 * at(glow2, in.uv)
        + 0.52 * at(glow3, in.uv) + 0.44 * at(glow4, in.uv);
    // The strength twice: three.js also multiplies by the alpha of the glow, 0.24 of all five weights.
    return encoded(at(image, in.uv) + 0.24 * 0.72 * glow);
}
";

/// One direction of a blur: what it reads and where it writes.
struct Blur {
    from: wgpu::BindGroup,
    to: Fbo,
}

/// Everything that depends on the size of the picture.
struct Sheet {
    scene: RenderTarget,
    bright: Fbo,
    bright_from: wgpu::BindGroup,
    /// Across and down for each of [`KERNELS`].
    blurs: Vec<[Blur; 2]>,
    dark_from: wgpu::BindGroup,
    lit_from: wgpu::BindGroup,
    picture: Fbo,
}

pub struct Painter {
    renderer: Renderer,
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    sampler: wgpu::Sampler,
    bright: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    dark: wgpu::RenderPipeline,
    lit: wgpu::RenderPipeline,
    sheet: Sheet,
}

impl Painter {
    pub fn new(device: Arc<wgpu::Device>, queue: Arc<wgpu::Queue>, size: [u32; 2]) -> Self {
        let [w, h] = size;
        // Its format must be the one of the target: only then does the scene get its samples.
        let renderer = Renderer::new_lazy(Arc::clone(&device), Arc::clone(&queue), LIGHT, w, h);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glow"),
            source: wgpu::ShaderSource::Wgsl(format!("{}{SHADER}", fullscreen::VS).into()),
        });
        let pipeline = |entry: &str, format: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(fullscreen::VS_ENTRY),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &[Some(format.into())],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bright = pipeline("bright", LIGHT);
        let blur = pipeline("blurred", LIGHT);
        let dark = pipeline("dark", PICTURE);
        let lit = pipeline("lit", PICTURE);
        let sheet = Sheet::new(
            &device,
            &queue,
            &sampler,
            [&bright, &blur, &dark, &lit],
            size,
        );
        Self {
            renderer,
            device,
            queue,
            sampler,
            bright,
            blur,
            dark,
            lit,
            sheet,
        }
    }

    pub fn resize(&mut self, size @ [w, h]: [u32; 2]) {
        self.renderer.resize(w, h);
        let pipelines = [&self.bright, &self.blur, &self.dark, &self.lit];
        self.sheet = Sheet::new(&self.device, &self.queue, &self.sampler, pipelines, size);
    }

    /// The picture, another one after a new size.
    pub fn picture(&self) -> &Fbo {
        &self.sheet.picture
    }

    pub fn draw(&mut self, desk: &mut Desk, camera: &PerspectiveCamera) {
        let sheet = &self.sheet;
        self.renderer
            .render_to(&mut desk.scene, camera, &sheet.scene);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut pass = |to: &Fbo, pipeline, from| {
            fullscreen::draw(&mut encoder, &to.view, Load::Clear, pipeline, from);
        };
        // The glow shows only round a lamp that is on.
        if desk.lit() {
            pass(&sheet.bright, &self.bright, &sheet.bright_from);
            for blur in sheet.blurs.iter().flatten() {
                pass(&blur.to, &self.blur, &blur.from);
            }
            pass(&sheet.picture, &self.lit, &sheet.lit_from);
        } else {
            pass(&sheet.picture, &self.dark, &sheet.dark_from);
        }
        self.queue.submit([encoder.finish()]);
    }
}

fn view(binding: u32, texture: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(texture),
    }
}

impl Sheet {
    fn new(
        device: &Arc<wgpu::Device>,
        queue: &wgpu::Queue,
        sampler: &wgpu::Sampler,
        [bright, blur, dark, lit]: [&wgpu::RenderPipeline; 4],
        [w, h]: [u32; 2],
    ) -> Self {
        let bind = |pipeline: &wgpu::RenderPipeline, rest: &[wgpu::BindGroupEntry<'_>]| {
            let mut entries = vec![wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Sampler(sampler),
            }];
            entries.extend_from_slice(rest);
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        };
        let scene = RenderTarget::new(device, w, h, LIGHT);
        scene.set_samples(4);
        let picture = Fbo::new(device, "desk", w, h, PICTURE);
        let mut size = [w, h].map(|side| side.div_ceil(2));
        let light = |[w, h]: [u32; 2]| Fbo::new(device, "glow", w, h, LIGHT);
        let bright_to = light(size);
        let mut blurs: Vec<[Blur; 2]> = Vec::new();
        for kernel in KERNELS {
            let step = |to: Fbo, from: &Fbo, [x, y]: [f32; 2]| {
                let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("blur"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let [dx, dy] = to.texel();
                let values = [x * dx, y * dy, kernel, 0.0].map(f32::to_le_bytes);
                queue.write_buffer(&uniform, 0, values.as_flattened());
                let shape = wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                };
                let from = bind(blur, &[view(1, &from.view), shape]);
                Blur { from, to }
            };
            let last = blurs.last().map_or(&bright_to, |[_, down]| &down.to);
            let across = step(light(size), last, [1.0, 0.0]);
            let down = step(light(size), &across.to, [0.0, 1.0]);
            blurs.push([across, down]);
            size = size.map(|side| side.div_ceil(2));
        }
        let image = || view(1, &scene.color_view);
        let glow = (3..).zip(&blurs);
        let glow = glow.map(|(place, [_, down])| view(place, &down.to.view));
        let all: Vec<_> = std::iter::once(image()).chain(glow).collect();
        Self {
            bright_from: bind(bright, &[image()]),
            dark_from: bind(dark, &[image()]),
            lit_from: bind(lit, &all),
            bright: bright_to,
            blurs,
            scene,
            picture,
        }
    }
}
