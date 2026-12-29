import assert from 'node:assert/strict'
import { test } from 'node:test'
import { controllerApi, deskProblem, LEVER_STATUS } from './controller.ts'

const lever = {
    source: 6,
    points: 7,
    zone: 5,
    emergency: 14.5,
    brake: 1,
    low: 300,
    neutral: 0,
    high: 3486
}
const desk = { board: 'Pico 2 W', version: '3', layout: 1, levers: [lever] }

/** Answers like the backend and returns what was sent to `set_lever`. */
function backend(config: object) {
    const sent: unknown[] = []
    const invoke = async (command: string, args: unknown) => {
        if (command === 'controller_config') return config
        sent.push(args)
    }
    const window = { __TAURI_INTERNALS__: { invoke } }
    Object.assign(globalThis, { window })
    return sent
}

test('a change keeps what was changed on the desk since', async () => {
    const sent = backend({ ...desk, revision: 8 })
    await controllerApi.setLever(0, { zone: 7 })
    const whole = { lever: 0, zone: 7, emergency: 14.5, brake: true }
    assert.deepEqual(sent, [{ ...whole, revision: 8 }])
})

test('older firmware has no revision', async () => {
    const sent = backend(desk) as { revision?: number }[]
    await controllerApi.setLever(0, { zone: 7 })
    assert.equal(sent[0].revision, undefined)
})

test('a lever without an angle is not called uncalibrated', () => {
    const { off, ok, noSensor, notCalibrated, searching } = LEVER_STATUS
    const problem = (...status: number[]) =>
        deskProblem({
            levers: status.map((s) => ({ raw: 0, status: s })),
            lampSupply: true,
            powerBoard: true
        })
    assert.equal(problem(ok, ok, off), null)
    assert.equal(problem(noSensor, notCalibrated), 'noSensor')
    assert.equal(problem(ok, noSensor, off), 'noSensor')
    assert.equal(problem(noSensor, searching), 'searching')
    assert.deepEqual(problem(ok, notCalibrated), { calibrate: 1 })
})

test('service warnings keep faults visible while prioritizing moving levers and missing calibration', () => {
    const healthy = {
        lampSupply: true,
        powerBoard: true,
        levers: [{ raw: 200, status: 1, fault: 0 }]
    }
    assert.equal(deskProblem(healthy), null)
    assert.equal(
        deskProblem({ ...healthy, lampShort: true, lampSupply: false }),
        'supplyFault'
    )
    assert.equal(deskProblem({ ...healthy, weakFive: true }), 'supplyFault')
    const motor = { raw: 210, status: 1, fault: 5 }
    assert.equal(deskProblem({ ...healthy, levers: [motor] }), 'motorFault')
    assert.equal(
        deskProblem({ ...healthy, levers: [motor, { raw: 0, status: 5 }] }),
        'searching'
    )
    assert.deepEqual(
        deskProblem({ ...healthy, levers: [{ ...motor, status: 4 }] }),
        { calibrate: 0 }
    )
})
