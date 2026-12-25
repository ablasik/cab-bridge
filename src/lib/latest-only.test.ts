import assert from 'node:assert/strict'
import { test } from 'node:test'
import { latestOnly } from './latest-only.ts'

test('ten quick changes never overlap and the last one arrives', async () => {
    const sent: number[] = []
    let running = 0
    const commit = latestOnly(async (value: number) => {
        assert.equal(++running, 1)
        await new Promise((r) => setTimeout(r, 5))
        sent.push(value)
        running--
    })
    const done = await Promise.all(
        Array.from({ length: 10 }, (_, i) => commit(i))
    )
    assert.deepEqual(sent, [0, 9])
    assert.equal(done.filter(Boolean).length, 1)
    assert.equal(await commit(3), true)
    assert.deepEqual(sent, [0, 9, 3])
})
