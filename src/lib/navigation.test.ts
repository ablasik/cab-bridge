import { test } from 'node:test'
import assert from 'node:assert/strict'
import { screenWindow, moveItem, sectionOf, shortcuts } from './navigation.ts'

test('existing keyboard bindings keep their targets under the new navigation', () => {
    assert.deepEqual(shortcuts.slice(0, 6), [
        'desk',
        'levers',
        'buttons',
        'screen',
        'settings',
        'twin'
    ])
    assert.deepEqual(shortcuts.map(sectionOf), [
        'desk',
        'desk',
        'desk',
        'desk',
        'settings',
        'desk',
        'vehicles',
        'service'
    ])
    assert.equal(sectionOf('editor'), 'vehicles')
})
test('LCD reorder preserves hidden controls and every mapping without modifying the active vehicle', () => {
    const a = { label: 'A', hidden: false },
        b = { label: 'B', hidden: true },
        c = { label: 'C', confirm: true }
    const before = [a, b, c]
    const after = moveItem(before, 0, 2)
    assert.deepEqual(after, [b, c, a])
    assert.equal(after[1], c)
    assert.deepEqual(before, [a, b, c])
    assert.deepEqual(moveItem(after, 2, 0), before)
    for (const i of [-1, 0, 3]) assert.equal(moveItem(before, 0, i), before)
})

test('IPS previews five visible commands in firmware order, keeping the last page full', () => {
    const commands = Array.from({ length: 9 }, (_, i) => ({
        label: i,
        hidden: i === 2
    }))
    assert.deepEqual(screenWindow(commands, 1), {
        items: [commands[0], commands[1], ...commands.slice(3, 6)],
        selected: 1
    })
    assert.deepEqual(screenWindow(commands, 8), {
        items: commands.slice(4),
        selected: 4
    })
    assert.equal(screenWindow(commands, 2).selected, -1)
    assert.deepEqual(screenWindow([], 0), { items: [], selected: -1 })
})
