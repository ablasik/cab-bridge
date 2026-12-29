import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
    cruiseTravel,
    cruiseFromStop,
    centeredDrive,
    needsManualNeutral
} from './lever.ts'

test('auto-neutral belongs only to module drives with the S1 or S6 curve', () => {
    const base = { source: 6, feel: 1, brake: false, points: 5 }
    for (const source of [6, 7, 10, 11])
        for (const feel of [1, 6]) {
            const lever = { ...base, source, feel }
            assert.equal(centeredDrive(lever), true)
            assert.equal(needsManualNeutral(lever), false)
            assert.equal(centeredDrive({ ...lever, brake: true }), false)
        }
    for (const source of [0, 1, 2, 3, 4, 14]) {
        assert.equal(centeredDrive({ ...base, source }), false)
    }
    for (const feel of [0, 5, 7, 8, 9]) {
        const lever = { ...base, feel }
        assert.equal(centeredDrive(lever), false)
        assert.equal(needsManualNeutral(lever), true)
        assert.equal(needsManualNeutral({ ...lever, points: 7 }), false)
        assert.equal(needsManualNeutral({ ...lever, brake: true }), false)
    }
})

test('Dragon S4 has OFF at the low end and never needs a neutral point', () => {
    const cruise = { source: 6, feel: 4, points: 5, brake: false }
    assert.equal(cruiseFromStop(cruise), true)
    assert.equal(needsManualNeutral(cruise), false)
    assert.equal(centeredDrive(cruise), false)
    assert.equal(cruiseFromStop({ ...cruise, brake: true }), false)
    assert.equal(cruiseFromStop({ ...cruise, source: 4 }), false)
})

test('S4 serial readings do not jump to half travel as OFF is released', () => {
    assert.deepEqual(
        [-1, 0, 8192, 8193, 12288, 16383].map(cruiseTravel),
        [-1, 0, 0, 0, 8192, 16383]
    )
})
