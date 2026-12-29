import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createElement } from 'react'
import { create } from '@react-three/test-renderer'
import { readFileSync } from 'node:fs'
import { gunzipSync } from 'node:zlib'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { createServer } from 'vite'

test('React Three Fiber updates the mounted assembly without changing CAD geometry', async () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true
    const vite = await createServer({
        configFile: false,
        server: { middlewareMode: true, ws: false, hmr: false, watch: null },
        optimizeDeps: { noDiscovery: true }
    })
    let view
    try {
        const { Assembly } = await vite.ssrLoadModule(
            '/src/features/twin/assembly.tsx'
        )
        const data = gunzipSync(readFileSync('src/assets/desk/desk.glb.gz'))
        const { scene } = await new GLTFLoader().parseAsync(
            data.buffer.slice(
                data.byteOffset,
                data.byteOffset + data.byteLength
            ),
            ''
        )
        const parts = []
        scene.traverse((node) => {
            if (node.isMesh) parts.push(node)
        })
        const { pivots } = scene.userData
        const render = (active) =>
            createElement(Assembly, {
                parts,
                pivots,
                frame: {
                    angles: active ? [30, -15] : [0, 0],
                    turns: [0, active ? 6 : 0],
                    push: active ? 2 : 0,
                    pressed: active ? [63] : [],
                    dashboard: { lights: active ? { 63: '#ff0000' } : {} }
                }
            })
        view = await create(render(false))
        const get = (name) => view.scene.findByProps({ name }).instance
        assert.equal(get('drive').rotation.x, 0)
        assert.equal(get('lamp_63').material.emissive.getHex(), 0)
        assert.equal(get('navy').material.normalMap.image.width, 256)
        const expected = {
            navy: ['PETG-CF Dusk Blue', 0x475d76],
            drive_yellow: ['PETG yellow', 0xf2c230],
            alerter: ['PETG yellow', 0xf2c230],
            brake_black: ['PETG black', 0x26282c],
            blackSteel: ['Steel black', 0x2b2d31],
            lamp_4: ['Lamp ring red', 0xff3b30],
            lamp_6: ['Lamp ring yellow', 0xffc400],
            lamp_11: ['Lamp ring blue', 0x3d8bff],
            lamp_63: ['Lamp ring white', 0xf4f7ff]
        }
        for (const [name, [label, rgb]] of Object.entries(expected)) {
            const source = scene.getObjectByName(name).material
            assert.equal(source.name, label)
            assert.equal(get(name).material.color.getHex(), rgb, name)
        }
        assert.equal(get('drive_yellow').material.metalness, 0)
        assert.equal(get('blackSteel').material.metalness, 1)
        assert.equal(get('glass').material.roughness, 0.05)
        assert.equal(get('feet').material.opacity, 0.5)
        const paint = get('navy').material
        await view.update(render(true))
        assert.ok(Math.abs(get('drive').rotation.x - Math.PI / 6) < 1e-6)
        assert.ok(Math.abs(get('brake').rotation.x + Math.PI / 12) < 1e-6)
        assert.equal(get('lamp_63').material.emissive.getHex(), 0xff0000)
        assert.ok(get('cap_63').position.z < 0)
        assert.equal(get('knob_menu').rotation.z, -Math.PI / 2)
        assert.ok(get('knob_menu').position.z < 0)
        assert.equal(
            get('drive_yellow').geometry,
            scene.getObjectByName('drive_yellow').geometry
        )
        assert.equal(get('navy').material, paint)
        assert.equal(get('lamp_60').material.emissive.getHex(), 0)
        assert.equal(
            scene.getObjectByName('lamp_63').material.emissive.getHex(),
            0
        )
        await view.update(render(false))
        assert.equal(get('cap_63').position.z, 0)
        assert.equal(get('lamp_63').material.emissive.getHex(), 0)
    } finally {
        await view?.unmount()
        await vite.close()
        delete globalThis.IS_REACT_ACT_ENVIRONMENT
    }
})
