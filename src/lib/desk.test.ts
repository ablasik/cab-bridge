import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import {
    allFunctions,
    assignButton,
    assignLever,
    functionKey
} from './functions.ts'
import { profileSchema } from '../features/editor/schemas/profile-schema.ts'
import { place, stepHysteresis, travel } from './lever.ts'
import { readLever } from './readout.ts'

const desk = () =>
    JSON.parse(readFileSync('profiles/impuls2-desk.json', 'utf8'))

test('a lever is drawn where it stands, also across the wrap of the magnet', () => {
    const pot = { source: 1, points: 5, low: 1000, neutral: 0, high: 5000 }
    assert.equal(place(pot, 2000), 0.25)
    assert.equal(place(pot, 9000), 1)
    const magnet = { source: 6, points: 7, low: 300, neutral: 0, high: 3486 }
    assert.equal(place(magnet, 3941), 0.5)
    assert.equal(place(magnet, 350), 0)
    assert.equal(place({ ...magnet, points: 3 }, 3941), null)
})

test('captured positions must go one way', () => {
    assert.equal(stepHysteresis([100, 400, 1000]), 100)
    assert.equal(stepHysteresis([1000, 400, 100]), 100)
    assert.equal(stepHysteresis([100, 400, 300]), null)
    assert.equal(stepHysteresis([100, 100]), null)
})

test('a function that loses its button can be chosen again', () => {
    const profile = desk()
    const all = allFunctions(profile).map(functionKey).sort()
    assert.equal(new Set(all).size, all.length)
    const horn = profile.buttons.find((b: { index: number }) => b.index === 8)
    const whistle = allFunctions(profile).find((f) => f.name === 'Whistle')!

    const changed = assignButton(profile, 8, whistle)
    assert.equal(changed.buttons.find((b) => b.index === 8)?.name, 'Whistle')
    assert.deepEqual(
        changed.functions?.map((f) => f.name),
        ['Horn Low']
    )
    assert.deepEqual(allFunctions(changed).map(functionKey).sort(), all)

    const back = assignButton(changed, 8, changed.functions![0])
    assert.deepEqual(back.buttons, profile.buttons)
    assert.deepEqual(back.functions, [])
    assert.equal(horn.name, 'Horn Low')
    const none = assignButton(profile, 8, null)
    assert.equal(none.buttons.length, profile.buttons.length - 1)
})

test('a switch keeps its state topic on another button', () => {
    const profile = desk()
    const spring = allFunctions(profile).find((f) => f.name === 'Spring brake')!
    const moved = assignButton(profile, 62, spring)
    const { index: _index, ...rest } = moved.buttons.find(
        (b) => b.index === 62
    )!
    assert.deepEqual(rest, spring)
    assert.ok(rest.stateTopic && rest.offTopic && rest.rest === 0)
})

test('a drive lever has its neutral in the middle', () => {
    const traxx = [0, 0.5, 1].map((part) => travel(3, part, 0, 7))
    assert.deepEqual(traxx, [0, 3, 7])
    const eu07 = [0, 0.25, 0.5, 1].map((part) => travel(0, part, 0, 43))
    assert.deepEqual(eu07, [0, 0, 0, 43])
    assert.equal(travel(undefined, 0.5, 0, 4), 2)
})

test('levers swap their functions', () => {
    const swapped = assignLever(desk(), 0, 1).axes
    assert.deepEqual(
        swapped.map((a) => a.index),
        [1, 0, 8]
    )
})

test('every bundled profile can be saved in the editor', () => {
    const files = readdirSync('profiles').filter((f) => !f.startsWith('_'))
    assert.equal(files.length, 13)
    for (const file of files) {
        const profile = JSON.parse(readFileSync(`profiles/${file}`, 'utf8'))
        // The backend fills in what a file leaves out.
        profile.screenControls ??= []
        const { error } = profileSchema.safeParse(profile)
        assert.equal(error?.message, undefined, file)
    }
})

test('a cruise control with offBelow reads OFF at and below neutral, then its value', () => {
    const profile = JSON.parse(
        readFileSync('profiles/dragon2-desk.json', 'utf8')
    )
    const cruise = profile.axes.find(
        (a: { offBelow?: number }) => a.offBelow !== undefined
    )
    assert.ok(cruise)
    const at = (raw: number) => readLever(cruise, raw, false)
    assert.equal(at(0).value, '-1.0')
    assert.equal(at(8192).value, '-1.0')
    assert.equal(at(16383).value, '120.0')
    // not a drive lever: no percent, no "Emergency"
    assert.equal(at(16383).word, undefined)
    assert.equal(at(16383).detail, undefined)
})
