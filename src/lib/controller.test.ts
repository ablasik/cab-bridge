import assert from 'node:assert/strict'
import { test } from 'node:test'
import { controllerApi } from './controller.ts'

const lever = {
    source: 6,
    points: 7,
    zone: 5,
    emergency: 14.5,
    brake: 1,
    feel: 10,
    low: 300,
    neutral: 0,
    high: 3486
}
const desk = { board: 'Pico 2 W', version: '3', layout: 1, levers: [lever] }

/** Answers like the backend and returns what was sent to `set_lever`. */
function backend(config: object, state: object = {}) {
    const sent: unknown[] = []
    const invoke = async (command: string, args: unknown) => {
        if (command === 'controller_config') return config
        if (command === 'controller_state') return state
        sent.push(args)
    }
    const window = { __TAURI_INTERNALS__: { invoke } }
    Object.assign(globalThis, { window })
    return sent
}

test('a change keeps what was changed on the desk since', async () => {
    const sent = backend({ ...desk, revision: 8 })
    await controllerApi.setLever(0, { zone: 7 })
    const whole = { lever: 0, zone: 7, emergency: 14.5, brake: true, feel: 10 }
    assert.deepEqual(sent, [{ ...whole, revision: 8 }])
})

test('older firmware has no revision', async () => {
    const sent = backend(desk) as { revision?: number }[]
    await controllerApi.setLever(0, { zone: 7 })
    assert.equal(sent[0].revision, undefined)
})

test('an order of a newer firmware is left out', async () => {
    const motor = { raw: 1, status: 1, motorOrders: ['again', 'polish'] }
    backend(desk, { levers: [motor], lampSupply: true })
    const { levers } = await controllerApi.live()
    assert.deepEqual(levers[0].motorOrders, ['again'])
})
