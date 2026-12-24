import assert from 'node:assert/strict'
import { test } from 'node:test'
import { applyLanguage, t, tMessage, tText } from './i18n.ts'
import { messages, texts } from './pl.ts'

Object.assign(globalThis, { document: { documentElement: {} } })

test('translations keep every placeholder', () => {
    for (const [source, target] of Object.entries({ ...texts, ...messages })) {
        const names = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort()
        assert.deepEqual(names(target), names(source), source)
        assert.ok(target.trim(), source)
    }
})

test('UI texts follow the language', () => {
    assert.equal(t('Saved "{name}"', { name: 'x' }), 'Saved "x"')
    applyLanguage('pl')
    assert.equal(t('Saved "{name}"', { name: 'x' }), 'Zapisano „x”')
    assert.equal(tText('Train Brake'), 'Hamulec zespolony')
    assert.equal(tText('My own lever'), 'My own lever')
})

test('backend messages are translated with their details', () => {
    applyLanguage('pl')
    assert.equal(tMessage('Port COM3 not found'), 'Nie znaleziono portu COM3')
    assert.equal(
        tMessage('axes.0.name: Axis name required'),
        'axes.0.name: Oś musi mieć nazwę'
    )
    assert.equal(tMessage('os error 5'), 'os error 5')
    applyLanguage('en')
    assert.equal(tMessage('Port COM3 not found'), 'Port COM3 not found')
})
