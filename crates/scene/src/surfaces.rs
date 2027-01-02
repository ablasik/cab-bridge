//! The grain of printed parts.

use std::sync::Arc;

use threers::core::{BufferAttribute, ObjectArena, ObjectKind};
use threers::prelude::*;

/// A tile of layer lines and noise as a normal map, from a seeded height field.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "colours of a small picture"
)]
fn grain() -> Texture {
    const N: usize = 256;
    let mut seed = 19u32;
    let height: Vec<f32> = (0..N * N)
        .map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let line = ((i / N) as f32 * std::f32::consts::FRAC_PI_2).sin();
            (f64::from(seed) / 4_294_967_296.0) as f32 - 0.5 + 0.45 * line
        })
        .collect();
    #[expect(
        clippy::indexing_slicing,
        reason = "both are taken modulo N, and `height` holds N * N"
    )]
    let at = |x: usize, y: usize| height[(y % N) * N + x % N];
    let mut texels = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let dx = at(x + N - 1, y) - at(x + 1, y);
            let dy = at(x, y + N - 1) - at(x, y + 1);
            let scale = 127.0 / (dx * dx + dy * dy + 1.0).sqrt();
            texels.extend([
                (128.0 + scale * dx) as u8,
                (128.0 + scale * dy) as u8,
                (128.0 + scale) as u8,
                255,
            ]);
        }
    }
    let mut t = Texture::new(N as u32, N as u32, TextureFormat::Rgba8Unorm, texels);
    t.flip_y = false;
    t.wrap_s = TextureWrap::Repeat;
    t.wrap_t = TextureWrap::Repeat;
    t
}

/// Texture coordinates in millimetres, so the grain has one size on every part.
fn unwrap(g: &mut BufferGeometry) {
    let (Some(pos), Some(norm)) = (g.get_attribute("position"), g.get_attribute("normal")) else {
        return;
    };
    let uv = pos
        .array
        .as_chunks::<3>()
        .0
        .iter()
        .zip(norm.array.as_chunks::<3>().0)
        .flat_map(|(p, n)| {
            let top = n[2].abs() > 0.72;
            let across = if top || n[1].abs() > n[0].abs() {
                p[0]
            } else {
                p[1]
            };
            [across / 12.8, if top { p[1] } else { p[2] } / 12.8]
        })
        .collect();
    g.set_attribute("uv", BufferAttribute::new(uv, 2));
}

pub fn finish(arena: &mut ObjectArena) {
    let grain = Arc::new(grain());
    let mut done = crate::Shared::new();
    for (_, node) in &mut arena.nodes {
        let ObjectKind::Mesh(mesh) = &mut node.kind else {
            continue;
        };
        let Material::Standard(plain) = mesh.material.as_ref() else {
            continue;
        };
        if !printed(&node.name) {
            continue;
        }
        unwrap(Arc::make_mut(&mut mesh.geometry));
        let old = Arc::as_ptr(&mesh.material);
        let new = done.entry(old).or_insert_with(|| {
            let mut m = plain.clone();
            let depth = if node.name == "navy" { 0.105 } else { 0.065 };
            m.normal_scale = Vector2::new(depth, depth);
            m.normal_map = Some(Arc::clone(&grain));
            Arc::new(m.into())
        });
        mesh.material = Arc::clone(new);
    }
}

/// The loader keeps no material names, so the PETG parts are known by the names of their nodes.
fn printed(name: &str) -> bool {
    let kind = name.split('_').next().unwrap_or(name);
    matches!(
        kind,
        "alerter"
            | "black"
            | "ink"
            | "navy"
            | "red"
            | "brake"
            | "drive"
            | "brakePlate"
            | "drivePlate"
            | "knob"
    )
}
