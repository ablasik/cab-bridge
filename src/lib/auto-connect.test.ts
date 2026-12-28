import assert from 'node:assert/strict'
import { test } from 'node:test'
import { autoConnect } from './auto-connect.ts'

for (const [cancelAt, expected] of [
    [800, []],
    [2000, ['COM1']],
    [500, ['COM1', 'disconnect']],
    [null, ['COM1', 'disconnect', 'COM1']]
] as const) {
    const name =
        cancelAt === null
            ? 'retry a silent port'
            : `cancel startup during the ${cancelAt} ms wait`
    test(name, async () => {
        const controller = new AbortController()
        const calls: string[] = []
        const wait = async (ms: number) => {
            if (ms === cancelAt) controller.abort()
        }
        await autoConnect(
            {
                listSerialPorts: async () => ['COM1'],
                serialConnect: async (port) => {
                    calls.push(port)
                },
                serialDisconnect: async () => {
                    calls.push('disconnect')
                }
            },
            { port: 'COM1', baud: 115200 },
            controller.signal,
            async (ms) => {
                await wait(ms)
                return false
            },
            wait
        )
        assert.deepEqual(calls, expected)
    })
}

test('changing port during discovery cancels the startup connection', async () => {
    const controller = new AbortController()
    await autoConnect(
        {
            listSerialPorts: async () => {
                controller.abort()
                return ['COM1']
            },
            serialConnect: async () => assert.fail(),
            serialDisconnect: async () => assert.fail()
        },
        { port: 'COM1', baud: 115200 },
        controller.signal,
        async () => false,
        async () => {}
    )
})

test('a healthy Wi-Fi connection skips USB discovery and reset', async () => {
    const calls: string[] = []
    await autoConnect(
        {
            listSerialPorts: async () => assert.fail(),
            serialConnect: async (port) => {
                calls.push(port)
            },
            serialDisconnect: async () => assert.fail()
        },
        { port: 'dragonbridge.local', baud: 115200 },
        new AbortController().signal,
        async () => true,
        async () => {}
    )
    assert.deepEqual(calls, ['dragonbridge.local'])
})
