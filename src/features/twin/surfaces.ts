import {
    DataTexture,
    RepeatWrapping,
    LinearFilter,
    LinearMipmapLinearFilter,
    BufferAttribute,
    type BufferGeometry
} from 'three'

// Tile a seeded height field in millimetres without biasing CAD roughness.
export function finish() {
    const n = 256,
        height = new Float32Array(n * n)
    let seed = 19
    for (let i = 0; i < height.length; i++) {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
        height[i] =
            seed / 4294967296 -
            0.5 +
            0.45 * Math.sin((Math.floor(i / n) * Math.PI) / 2)
    }
    const normal = new Uint8Array(n * n * 4)
    for (let y = 0; y < n; y++)
        for (let x = 0; x < n; x++) {
            const i = y * n + x,
                at = (a: number, b: number) =>
                    height[((b + n) % n) * n + ((a + n) % n)]
            const dx = at(x - 1, y) - at(x + 1, y),
                dy = at(x, y - 1) - at(x, y + 1)
            const scale = 127 / Math.hypot(dx, dy, 1)
            normal.set(
                [128 + scale * dx, 128 + scale * dy, 128 + scale, 255],
                4 * i
            )
        }
    const t = new DataTexture(normal, n, n)
    t.wrapS = t.wrapT = RepeatWrapping
    t.generateMipmaps = true
    t.minFilter = LinearMipmapLinearFilter
    t.magFilter = LinearFilter
    t.anisotropy = 4
    t.needsUpdate = true
    return t
}

// CAD exports are unwrapped here, before useLoader caches them. Keep grain
// size identical across parts. Cylinders use the side coordinate on each flank.
export function unwrap(g: BufferGeometry) {
    const pos = g.getAttribute('position'),
        norm = g.getAttribute('normal')
    const uv = new Float32Array(pos.count * 2)
    for (let i = 0; i < pos.count; i++) {
        const x = pos.getX(i),
            y = pos.getY(i),
            z = pos.getZ(i)
        const top = Math.abs(norm.getZ(i)) > 0.72
        uv[i * 2] =
            (top || Math.abs(norm.getY(i)) > Math.abs(norm.getX(i)) ? x : y) /
            12.8
        uv[i * 2 + 1] = (top ? y : z) / 12.8
    }
    g.setAttribute('uv', new BufferAttribute(uv, 2))
}
