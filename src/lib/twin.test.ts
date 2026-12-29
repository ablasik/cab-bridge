import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { gunzipSync } from 'node:zlib'
import {
    angle,
    bit,
    curves,
    dashboard,
    position,
    rings,
    slots
} from './twin.ts'
import type { ControllerConfig, ControllerLive } from './controller.ts'
import type { ControllerProfile } from '../types/profile.ts'

test('CAD has two handles, an LCD in mm and a mesh for every lamp', () => {
    const data = gunzipSync(readFileSync('src/assets/desk/desk.glb.gz'))
    assert.equal(data.toString('ascii', 0, 4), 'glTF')
    const glb = JSON.parse(
        data.toString('utf8', 20, 20 + data.readUInt32LE(12))
    )
    const names = glb.nodes.map((n: { name: string }) => n.name)
    for (const name of [
        'drive_black',
        'brake_black',
        ...rings.map((i) => 'lamp_' + i)
    ])
        assert.ok(names.includes(name), name)
    assert.equal(new Set(rings).size, 18)
    const meta = glb.scenes[0].extras
    assert.equal(meta.lcd.length, 3)
    assert.ok(Math.abs(meta.width / meta.height - 1.5) < 0.01)
})
test('real encoder endpoints take precedence over a processed axis, including descending calibration', () => {
    const config = {
        revision: 2,
        levers: [{ source: 10 }, { source: 6, low: 4500, high: 500 }]
    } as ControllerConfig
    const state = {
        revision: 2,
        levers: [
            { raw: 0, status: 0 },
            { raw: 3500, status: 1 }
        ]
    } as ControllerLive
    assert.deepEqual(slots(config), [1, 0])
    assert.equal(position(1, [0, 0], config, state), 0.25)
    assert.equal(position(0, [0, 0], config, state), null)
    assert.equal(position(1, [0, -1], null, null), null)
    assert.equal(position(0, [16383], null, null), 1)
    assert.equal(angle(1, false), -44.3)
    assert.equal(angle(1, true), 44.3)
    assert.equal(angle(null, true), 0)
})
test('lamp commands override requested lamps through bit 63 and LCD keeps the simulator value', () => {
    const p = JSON.parse(
        readFileSync('profiles/impuls2-desk.json', 'utf8')
    ) as ControllerProfile
    const s = {
        timestamp: 1,
        gauges: { [p.gauges[0].mqttTopic]: 3.8 },
        lamps: { [p.leds[0].mqttTopic]: true }
    }
    assert.equal(bit('8000000000000000', 63), true)
    assert.ok(dashboard(p, s).lights[6])
    const d = dashboard(p, s, '8000000000000000')
    assert.deepEqual(Object.keys(d.lights), ['63'])
    assert.equal(d.lamps[0].on, true)
    assert.equal(d.gauges[0].value, '3.8 bar')
    assert.equal(d.gauges[0].part, 3.8 / 6)
    assert.equal(d.gauges[0].color, '#ff414a')
    assert.deepEqual(dashboard(p, null).lights, {})
})
test('all ten firmware curves are parsed in motor order with signed forces and full travel', () => {
    const all = curves(readFileSync('src-firmware/firmware/feels.h', 'utf8'))
    assert.equal(all.length, 10)
    assert.deepEqual(
        all.filter((c) => c.brake).map((c) => c.id),
        [2, 3, 10]
    )
    all.forEach(({ id, points }, i) => {
        assert.equal(id, i + 1)
        assert.equal(points[0].x, -44.44)
        assert.equal(points[points.length - 1].x, 44.44)
        assert.ok(points.every((p, j) => !j || points[j - 1].x < p.x))
    })
    assert.equal(all[0].points[1].y, -2.25)
})

test('demo starts, runs, brakes and releases without touching a real profile', async () => {
    const { atRest, press, sample } = await import('./demo.ts')
    const original = atRest()
    const turn = press(original, -1)
    assert.deepEqual(turn.turns, [1, 0])
    assert.deepEqual(original, atRest())
    assert.deepEqual(press(original, 0).lit, [60, 0])
    assert.ok(press(original, 63).lit.includes(63))
    assert.deepEqual(sample(5).axes, [1, 0])
    assert.deepEqual(sample(18).axes, [0.5, 1])
    assert.deepEqual(sample(24), sample(0))
})
