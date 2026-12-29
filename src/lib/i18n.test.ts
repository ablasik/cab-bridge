import assert from 'node:assert/strict'
import { test } from 'node:test'
import { applyLanguage, t, tMessage } from './i18n.ts'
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
})

test('backend messages are translated with their details', () => {
    applyLanguage('pl')
    assert.equal(tMessage('Port COM3 not found'), 'Nie znaleziono portu COM3')
    assert.equal(
        tMessage('Axis 0 needs a name; Locomotive required'),
        'Oś 0 musi mieć nazwę; Podaj pojazd'
    )
    assert.equal(tMessage('os error 5'), 'os error 5')
    applyLanguage('en')
    assert.equal(tMessage('Port COM3 not found'), 'Port COM3 not found')
})

test('calibration errors distinguish the neutral detent, range and sensor', () => {
    applyLanguage('pl')
    try {
        assert.equal(
            tMessage('Neutral is too close to an end stop.'),
            'Położenie neutralne jest zbyt blisko ogranicznika.'
        )
        assert.equal(
            tMessage('Store both end stops before neutral.'),
            'Zapisz oba skrajne położenia przed ustawieniem zera.'
        )
        assert.equal(
            tMessage('This lever does not use a manual neutral point.'),
            'Ta dźwignia nie wymaga ręcznego ustawiania zera.'
        )
        assert.equal(
            tMessage('The lever sensor does not answer'),
            'Czujnik dźwigni nie odpowiada'
        )
    } finally {
        applyLanguage('en')
    }
})
