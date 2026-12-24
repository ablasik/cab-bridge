import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'

// docs/simrail-mqtt-fields.json is a copy of the official SimRail wiki tables.
type Fields = Record<string, { fields: Record<string, string> }>
const docs: Fields = JSON.parse(
    readFileSync('docs/simrail-mqtt-fields.json', 'utf8')
)

const vehicleOf = (file: string) => {
    const name = file.replace(/(-desk|-basic)?\.json$/, '')
    return name === 'traxx-e186' ? 'e186' : name
}

const num = '-?\\d+(?:\\.\\d+)?'

// What the wiki text allows: single values and ranges. Null when it gives none.
function allowed(text: string) {
    const values = new Set<number>()
    const ranges: [number, number][] = []
    const t = text.replace(/[–—]/g, '-')
    // "-1 = off", "1, 2, 3 = speed", "0 - released"
    for (const m of t.matchAll(
        new RegExp(
            `(?<![\\d.])((?:${num}\\s*,\\s*)*${num})\\s*(?:=|-\\s+(?=[a-z]))`,
            'gi'
        )
    ))
        for (const v of m[1].split(',')) values.add(Number(v))
    // "0-43", "4...6", "10-120", "0 - 1 = 0%"
    for (const m of t.matchAll(
        new RegExp(`(?<![\\d.])(${num})\\s*(?:\\.\\.\\.|-)\\s*(${num})`, 'g')
    ))
        ranges.push([Number(m[1]), Number(m[2])])
    // "Range between 0 and 1", "From -1.001 (brake) to 1.0"
    for (const m of t.matchAll(
        new RegExp(
            `(?:between|from)\\s+(${num})[^.;]*?\\s(?:and|to)\\s+(${num})`,
            'gi'
        )
    ))
        ranges.push([Number(m[1]), Number(m[2])])
    // "0 when buttons are released", "should be set to 0 after the button returns"
    for (const m of t.matchAll(
        new RegExp(`(?:set to\\s+(${num})|(${num})\\s+when\\b)`, 'gi')
    ))
        values.add(Number(m[1] ?? m[2]))
    // "Any higher value sets limit in km/h"
    if (/any higher value/i.test(t))
        ranges.push([Math.max(...values) + 1, Infinity])
    return values.size || ranges.length ? { values, ranges } : null
}

function ok(text: string, v: number) {
    const a = allowed(text)
    if (!a) return null
    if (a.values.has(v)) return true
    // A range the wiki calls integers, such as 0-43, takes whole numbers only.
    return a.ranges.some(
        ([lo, hi]) =>
            v >= Math.min(lo, hi) &&
            v <= Math.max(lo, hi) &&
            (Number.isInteger(v) || !/\bint(eger)?s?\b/i.test(text))
    )
}

// Values a profile sends that the wiki does not give. Each one needs a try in the game
// and is listed in prototypes/vehicle-profiles/README.md. A new one fails the test.
const UNDOCUMENTED: Record<string, string[]> = {
    // The wiki gives only -1 and 1 for sanding and 1, 2, 3 for the horn; a released lever sends 0.
    br285: [
        '0 for physics_input_general/sanding_button',
        '0 for physics_input_general/horn_signal'
    ],
    ed250: ['0 for physics_input_general/horn_signal']
}

test('the allowed-value reader understands the wiki wording', () => {
    assert.equal(ok('Horn; 1 = low tone; 2 = high tone; 0 = default', 2), true)
    assert.equal(ok('Horn; 1 = low tone; 2 = high tone; 0 = default', 3), false)
    assert.equal(ok('0-43, integers values (as float)', 43), true)
    assert.equal(ok('0-43, integers values (as float)', 43.5), false)
    assert.equal(ok('0 - 1 = 0% - 100% of brightness', 0.4), true)
    assert.equal(ok('4...6 = full service', 5), true)
    assert.equal(ok('1, 2, 3 = selected speed', 3), true)
    assert.equal(ok('Range between -1 and 1.', -0.5), true)
    assert.equal(ok('0 - released; 1 - engaged', 1), true)
    assert.equal(ok('Drive handle being pressed', 1), null)
    // the dash of a range is not a minus sign
    assert.equal(ok('1–12 = 12 positions', -12), false)
    assert.equal(ok('0-43, integers values (as float)', -43), false)
})

for (const file of readdirSync('profiles')) {
    if (!file.endsWith('.json') || file.startsWith('_')) continue
    const vehicle = vehicleOf(file)

    test(`${file}: every field and value is in the SimRail wiki`, () => {
        const profile = JSON.parse(readFileSync(`profiles/${file}`, 'utf8'))
        const wiki = docs[vehicle]?.fields
        assert.ok(wiki, `no wiki tables for ${vehicle}`)
        const fieldOf = (topic: string) =>
            wiki[topic.toLowerCase()] ?? docs.radio.fields[topic.toLowerCase()]
        const problems: string[] = []

        const topic = (what: string, t: string, dir = 'physics_output_') => {
            if (!t.startsWith(dir) && !t.startsWith('trainset/'))
                problems.push(`${what}: ${t} is not a ${dir} topic`)
            if (fieldOf(t) === undefined)
                problems.push(`${what}: ${t} is not in the wiki`)
        }
        const input = (what: string, t: string, values: number[]) => {
            if (!t) return // an unassigned button
            if (!t.startsWith('physics_input_'))
                problems.push(`${what}: ${t} is not a physics_input_ topic`)
            const text = fieldOf(t)
            if (text === undefined) return topic(what, t, 'physics_input_')
            for (const v of values) {
                const r = ok(text, v)
                if (UNDOCUMENTED[vehicle]?.includes(`${v} for ${t}`)) {
                    assert.notEqual(r, true, `${v} for ${t} is documented now`)
                } else if (r === null)
                    problems.push(`${what}: ${t} has no documented values`)
                else if (!r)
                    problems.push(
                        `${what}: ${v} is not allowed for ${t}: ${text}`
                    )
            }
        }

        for (const a of profile.axes) {
            // A labelled lever sends one value per label, as the app counts them.
            const n = a.stepLabels?.length ?? 0
            const sent =
                n > 1
                    ? Array.from(
                          { length: n },
                          (_, i) =>
                              a.stepValues?.[i] ??
                              Math.min(a.outputMin + i, a.outputMax)
                      )
                    : [a.outputMin, a.outputMax]
            input(`axis ${a.name}`, a.mqttTopic, sent)
        }
        for (const b of profile.buttons) {
            // "Set" sends only its on value; the others send the off value on release.
            const sent =
                b.type === 'Set' ? [b.valueOn] : [b.valueOn, b.valueOff]
            if (b.rest != null) sent.push(b.rest)
            for (const t of [b.mqttTopic, ...(b.also ?? [])])
                input(`button ${b.name}`, t, sent)
            if (b.offTopic) input(`button ${b.name}`, b.offTopic, [b.valueOff])
            if (b.stateTopic) topic(`button ${b.name}`, b.stateTopic)
        }
        // Direction buttons: the value must be the one the wiki names for that word.
        const words: Record<string, string> = {
            Fwd: 'forward',
            Neutral: 'neutral',
            Rev: '(?:revers\\w*|backward)'
        }
        for (const b of profile.buttons) {
            const word = /^Direction (Fwd|Neutral|Rev)$/.exec(b.name)?.[1]
            const text = fieldOf(b.mqttTopic)
            if (!word || !text) continue
            const named = [
                ...text
                    .replace(/[–—]/g, '-')
                    .matchAll(
                        new RegExp(`(${num})\\s*=\\s*${words[word]}`, 'gi')
                    )
            ].map((m) => Number(m[1]))
            if (!named.includes(b.valueOn))
                problems.push(
                    `button ${b.name}: ${b.valueOn} is not "${word}" on ${b.mqttTopic}: ${text}`
                )
        }
        // A raise/lower (up/down, on/off, open/close) pair must act on the same
        // topics, and each value must be the one the wiki names with that word.
        const pairs: [string, string][] = [
            ['Raise', 'Lower'],
            ['Up', 'Down'],
            ['On', 'Off'],
            ['Open', 'Close']
        ]
        const topicsOf = (b: (typeof profile.buttons)[number]) =>
            [b.mqttTopic, ...(b.also ?? [])].sort().join(' ')
        for (const [pos, neg] of pairs)
            for (const up of profile.buttons) {
                const stem = new RegExp(`\\b${pos}\\b`)
                if (!stem.test(up.name)) continue
                const down = profile.buttons.find(
                    (b: { name: string }) =>
                        b.name === up.name.replace(stem, neg)
                )
                if (!down) continue
                // The wiki's "All pantographs lower" button covers every raise topic.
                if (
                    topicsOf(up) !== topicsOf(down) &&
                    !/all pantographs/i.test(fieldOf(down.mqttTopic) ?? '')
                )
                    problems.push(
                        `${up.name} and ${down.name} act on different topics: ${topicsOf(up)} / ${topicsOf(down)}`
                    )
                for (const [b, word] of [
                    [up, pos],
                    [down, neg]
                ] as const) {
                    const text = fieldOf(b.mqttTopic)
                    if (!text || !/panto/i.test(b.name)) continue
                    const named = [
                        ...text
                            .replace(/[–—]/g, '-')
                            .matchAll(
                                new RegExp(`(${num})\\s*=\\s*${word}`, 'gi')
                            )
                    ].map((m) => Number(m[1]))
                    if (!named.includes(b.valueOn))
                        problems.push(
                            `button ${b.name}: ${b.valueOn} is not "${word}" on ${b.mqttTopic}: ${text}`
                        )
                }
            }
        for (const c of profile.screenControls ?? [])
            input(
                `control ${c.label}`,
                c.mqttTopic,
                c.options.map((o: { value: number }) => o.value)
            )
        for (const l of profile.leds) topic(`lamp ${l.name}`, l.mqttTopic)
        for (const g of profile.gauges) topic(`gauge ${g.name}`, g.mqttTopic)

        assert.deepEqual(problems, [])
    })

    test(`${file}: the Polish text exists for every English label`, () => {
        const profile = JSON.parse(readFileSync(`profiles/${file}`, 'utf8'))
        const pl = profile.translations?.pl ?? {}
        const labels = new Set<string>([profile.description])
        for (const a of profile.axes) {
            labels.add(a.name)
            for (const s of a.stepLabels ?? []) labels.add(s)
        }
        for (const x of [
            ...profile.buttons,
            ...profile.leds,
            ...profile.gauges
        ])
            labels.add(x.name)
        for (const c of profile.screenControls ?? []) {
            labels.add(c.label)
            for (const o of c.options) labels.add(o.label)
        }
        for (const g of profile.buttonGroups ?? []) labels.add(g.label)
        const missing = [...labels].filter((l) => l && !(l in pl))
        assert.deepEqual(missing, [])
    })
}
