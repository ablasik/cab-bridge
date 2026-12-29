import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import {
    binding,
    compile,
    extraRest,
    fromPreset,
    protectedRange,
    release,
    sampleForce,
    profileSchema,
    validate
} from './haptics.ts'
import { curves } from './twin.ts'
import { imported, remove, upsert } from '../features/haptics/library.ts'
const all = curves(readFileSync('src-firmware/firmware/feels.h', 'utf8'))
const base = fromPreset(all[0], 'Training')
const band = protectedRange(all[0])
test('unmodified curves and all protected knots survive quantization', () => {
    for (const preset of all) {
        const p = fromPreset(preset, preset.en),
            guard = protectedRange(preset)
        assert.equal(compile(p, guard).error, null, p.name)
        assert.equal(extraRest(p.points, preset, guard), false)
        assert.deepEqual(imported(JSON.stringify(p)), p)
        for (const point of [...guard[2], guard[0], guard[1]]) {
            const changed = structuredClone(p)
            const i = changed.points.findIndex((a) => a.x === point.x)
            changed.points[i].away += 2
            changed.points[i].back += 2
            assert.ok(compile(changed, guard).error, p.name)
        }
    }
})
test('new detent restores to the selected angle without shifting neutral or emergency braking', () => {
    const p = {
        ...base,
        friction: 30,
        spring: 1,
        detents: [{ x: 1600, width: 800, force: 100 }]
    }
    const { points, error } = compile(p, band)
    assert.equal(error, null)
    assert.ok(extraRest(points, all[0], band))
    assert.ok(sampleForce(points, 1400, 0) > 0)
    assert.ok(sampleForce(points, 1800, 0) < 0)
    assert.equal(sampleForce(points, 0, 0), 0)
    assert.deepEqual(points.slice(0, band[2].length), band[2])
    for (const pt of points)
        assert.ok(
            sampleForce(points, pt.x, 2.4) <= sampleForce(points, pt.x, -2.4)
        )
    let sim = { x: 14, velocity: 0 }
    for (let i = 0; i < 100; i++)
        sim = release(points, p, sim.x, sim.velocity, 0.016)
    assert.ok(sim.x > 15 && sim.x < 16)
    assert.ok(Math.abs(sim.velocity) < 0.0001)
})
test('invalid input, energy injection, bad slopes, brake and neutral edits cannot arm', () => {
    assert.throws(() => imported('null'))
    assert.throws(() => imported(JSON.stringify({ ...base, points: [] })))
    for (const bad of [
        { version: 2 },
        { gain: 200 },
        { strength: 101 },
        { detents: [{ x: 4444, width: 100, force: 1 }] },
        { points: base.points.slice().reverse() }
    ]) {
        assert.equal(
            profileSchema.safeParse({ ...base, ...bad }).success,
            false
        )
    }
    const edit = structuredClone(base)
    edit.points.push({ ...edit.points[0] })
    assert.ok(validate(edit.points, band))
    assert.ok(
        compile({ ...base, detents: [{ x: 0, width: 800, force: 150 }] }, band)
            .error
    )
    const at = base.points.findIndex((p) => p.x === 4180)
    for (const [away, back] of [
        [5, 0],
        [-180, 180],
        [602, 602],
        [599, 599]
    ]) {
        const p = structuredClone(base)
        p.points[at] = { ...p.points[at], away, back }
        assert.ok(compile(p, band).error)
    }
    assert.ok(
        compile(
            { ...base, detents: [{ x: -3700, width: 800, force: 20 }] },
            band
        ).error
    )
})
test('vehicle links are independent per side and removed with the document', () => {
    const key = binding('Impuls', 0)
    const saved = upsert({ bindings: { [key]: base.name }, profiles: [] }, base)
    assert.equal(saved.bindings[binding('Impuls', 1)], undefined)
    assert.equal(saved.bindings[binding('Traxx', 0)], undefined)
    const edited = upsert(saved, { ...base, damping: 80 })
    assert.equal(edited.profiles.length, 1)
    assert.equal(edited.profiles[0].damping, 80)
    assert.deepEqual(remove(edited, base.name), { profiles: [], bindings: {} })
})
