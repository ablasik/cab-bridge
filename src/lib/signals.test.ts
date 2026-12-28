import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { DESK_FIRMWARE, versionProblem } from './controller.ts'
import { unreported } from './signals.ts'

const lamp = (name: string, mqttTopic: string) => ({
    index: 0,
    name,
    mqttTopic,
    threshold: 0.5,
    color: 'red'
})

test('names the lamps the game never reported', () => {
    const leds = [lamp('SHP', 'shp'), lamp('CA', 'ca'), lamp('No topic', '')]
    const state = { gauges: { ca: 0 }, lamps: { ca: false }, timestamp: 1 }
    assert.deepEqual(unreported({ leds, gauges: [] }, state), ['SHP'])
})

test('the app knows the firmware it comes with', () => {
    const header = readFileSync('src-firmware/firmware/app.h', 'utf8')
    assert.equal(header.match(/FIRMWARE_VERSION "([^"]+)"/)?.[1], DESK_FIRMWARE)
})

test('an older desk and an older app are told apart', () => {
    assert.equal(versionProblem(DESK_FIRMWARE), null)
    assert.equal(versionProblem('3.0.0'), 'oldFirmware')
    assert.equal(versionProblem('2.9.9'), 'oldFirmware')
    assert.equal(versionProblem('3.10.0'), 'oldApp')
    assert.equal(versionProblem('10.0.0'), 'oldApp')
})
