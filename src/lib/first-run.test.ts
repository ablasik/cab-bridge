import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
    anyButtonPressed,
    firstUncalibrated,
    nextFirstRunStep,
    type FirstRunInput
} from './first-run.ts'

const ready: FirstRunInput = {
    receiving: true,
    mqttConnected: true,
    hasVehicle: true,
    uncalibrated: null,
    buttonsPressed: true
}

test('the guide shows the first missing step and ends when all is done', () => {
    assert.equal(nextFirstRunStep(ready), null)
    assert.equal(
        nextFirstRunStep({ ...ready, buttonsPressed: false }),
        'buttons'
    )
    assert.equal(nextFirstRunStep({ ...ready, uncalibrated: 0 }), 'levers')
    assert.equal(nextFirstRunStep({ ...ready, hasVehicle: false }), 'vehicle')
    assert.equal(nextFirstRunStep({ ...ready, mqttConnected: false }), 'game')
    assert.equal(
        nextFirstRunStep({
            receiving: false,
            mqttConnected: false,
            hasVehicle: false,
            uncalibrated: 1,
            buttonsPressed: false
        }),
        'desk'
    )
})

test('the lever without a position is found by its axis index', () => {
    const axes = [{ index: 2 }, { index: 5 }]
    assert.equal(firstUncalibrated(axes, [-1, -1, 100, 0, 0, -1]), 5)
    assert.equal(firstUncalibrated(axes, [-1, -1, 100, 0, 0, 7]), null)
    assert.equal(firstUncalibrated(axes, [-1, -1, -1]), 2)
})

test('a lever end zone is not a button press', () => {
    // bit 9 is "200" in hexadecimal, bit 0 is "1"
    assert.equal(anyButtonPressed('0', 9), false)
    assert.equal(anyButtonPressed('200', 9), false)
    assert.equal(anyButtonPressed('201', 9), true)
    assert.equal(anyButtonPressed('2200', 9), true)
    assert.equal(anyButtonPressed('4', 9), true)
})
