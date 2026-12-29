import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { test } from 'node:test'
import { gunzipSync } from 'node:zlib'
import { STANDARD, cost, csv, printing, quote, rows } from './bom.ts'
import type { Parts, Slices } from './bom.ts'
import type { Tables } from './markdown.ts'
import { address, inline, plain, sections, table } from './markdown.ts'
import { CHAPTERS, scene } from './steps.ts'

const read = (file: string) => readFileSync(`hardware/platform/${file}`, 'utf8')
const tables: Tables = JSON.parse(readFileSync('docs/tables.json', 'utf8'))
const build = readFileSync('docs/2-build.mdx', 'utf8')
const parts: Parts = JSON.parse(read('parts.json'))
const slices: Slices = JSON.parse(read('cad/slice.json'))
const none = { have: {}, prices: {}, vat: false, shipping: 0 }
const list = (o = {}) => rows(tables, parts, slices, 4, { ...STANDARD, ...o })
const sum = (o: object, groups: string[]) =>
    cost(
        list(o).filter((r) => groups.includes(r.group)),
        none
    ).total

const nodes: string[] = (() => {
    const glb = gunzipSync(readFileSync('site/public/guide.glb.gz'))
    const head = glb.subarray(20, 20 + glb.readUInt32LE(12)).toString()
    const tree: { nodes: { name: string }[] } = JSON.parse(head)
    return tree.nodes.map((n) => n.name).filter((n) => n !== 'desk')
})()

test('the sums are those of docs.py', () => {
    const said = (words: RegExp) =>
        Number(words.exec(JSON.stringify(tables))![1])
    const solder = said(/Together ([\d.]+) PLN net for the parts of one desk/)
    const mech = said(/Together ([\d.]+) PLN net for one desk/)
    const two = said(/for one desk and ([\d.]+) PLN for two/)
    const near = (a: number, b: number) =>
        assert.ok(Math.abs(a - b) < 0.02, `${a} is not ${b}`)
    near(sum({}, ['Electronics to solder and plug in']), solder)
    near(sum({ ballast: true }, ['Mechanical parts']), mech)
    near(sum({ ballast: true, desks: 2 }, ['Mechanical parts']), two)
    near(quote(parts), 416.82)
})

test('options change the list', () => {
    const has = (o: object, part: RegExp) =>
        list(o).some((r) => part.test(r.part))
    assert.ok(has({}, /^Finished cables/) && !has({}, /^Crimp contact/))
    assert.ok(
        !has({ cables: 'own' }, /^Finished cables/) &&
            has({ cables: 'own' }, /^Crimp contact/)
    )
    assert.ok(
        !has({}, /^Steel balls/) && has({ ballast: true }, /^Steel balls/)
    )
    assert.ok(has({ wifi: false }, /Pico 2 with/) && has({}, /Pico 2 W with/))
    const ids = list({ cables: 'own', ballast: true }).map((r) => r.id)
    assert.equal(new Set(ids).size, ids.length)
    // One order of boards is enough for two desks, not for three.
    const boards = (desks: number) =>
        list({ desks }).find((r) => r.group === 'Circuit boards')!.buy
    assert.deepEqual([1, 2, 3].map(boards), [1, 1, 2])
})

test('what is at home costs nothing, open prices are named', () => {
    const all = list()
    const open = cost(all, none).open
    assert.ok(open.some((r) => r.part.startsWith('Raspberry')))
    const id = open[0].id
    const priced = cost(all, { ...none, prices: { [id]: 10 } })
    assert.equal(priced.open.length, open.length - 1)
    const have = Object.fromEntries(all.map((r) => [r.id, true]))
    assert.deepEqual(cost(all, { ...none, have }).total, 0)
    assert.equal(csv(all, none).split('\r\n').length, all.length + 1)
})

test('print weight and time are those of docs.py', () => {
    const said = /Together (\d+) g and (\d+) h (\d+) for the desk/.exec(
        JSON.stringify(tables)
    )!
    const { grams, minutes } = printing(slices, STANDARD)
    const total = Object.values(grams).reduce((a, b) => a + b, 0)
    assert.ok(Math.abs(total - Number(said[1])) < 1)
    assert.equal(minutes, Number(said[2]) * 60 + Number(said[3]))
})

test('every step of the guide has a scene', () => {
    const found = sections(build)
    for (const c of CHAPTERS) {
        const section = found.find((s) => s.title === c.section)
        assert.ok(section, `no chapter ${c.section}`)
        assert.equal(c.steps.length, section.steps.length, c.section)
        for (const [i, s] of c.steps.entries())
            for (const m of [...(s.add ?? []), ...(s.bench ?? [])])
                assert.ok(
                    nodes.some((n) => m.parts.test(n)),
                    `${c.section} ${i + 1}: nothing matches ${m.parts}`
                )
    }
})

test('the finished desk has every part', () => {
    const last = CHAPTERS.length - 1
    const { standing } = scene(nodes, last, 0)
    const left = nodes.filter(
        (n) => !standing.has(n) && !n.startsWith('Other levers')
    )
    assert.deepEqual(left, [])
})

test('markdown of the documents', () => {
    assert.deepEqual(inline('a **b** `c`'), [
        'a ',
        { kind: 'strong', text: 'b' },
        ' ',
        { kind: 'code', text: 'c' }
    ])
    assert.match(address('../LICENSE', '1-desk'), /blob\/master\/LICENSE$/)
    assert.equal(address('#a', '4-use'), '#/documents/4-use/a')
    assert.equal(
        address('2-build.mdx#cables', '4-use'),
        '#/documents/2-build/cables'
    )
    assert.ok(table(tables, 'model').length > 20)
})

// The rule of GitHub and rehype-slug for the anchor of a heading.
const anchors = (text: string) => {
    const seen = new Map<string, number>()
    return new Set(
        [...text.replace(/^```.*?^```/gms, '').matchAll(/^#+ (.*)$/gm)].map(
            ([, title]) => {
                const slug = plain(title)
                    .toLowerCase()
                    .replace(/[^\p{L}\p{N}\p{M}_\- ]/gu, '')
                    .replaceAll(' ', '-')
                const n = seen.get(slug) ?? 0
                seen.set(slug, n + 1)
                return n ? `${slug}-${n}` : slug
            }
        )
    )
}

test('every link and table of the documentation exists', () => {
    const chapters = readdirSync('docs').filter((f) => f.endsWith('.mdx'))
    assert.equal(chapters.length, 8)
    const texts = new Map(
        ['../README.md', ...chapters].map((f) => [
            f,
            readFileSync(`docs/${f}`, 'utf8')
        ])
    )
    const wrong: string[] = []
    const shown = new Set<string>()
    for (const [file, text] of texts) {
        for (const [, name] of text.matchAll(/<Table name="(\w+)"/g))
            if (tables[name]) shown.add(name)
            else wrong.push(`${file}: table ${name}`)
        for (const [, href] of text.matchAll(/\]\(([^)\s]+)\)/g)) {
            if (/^(https?|mailto):/.test(href)) continue
            const [to, anchor] = href.split('#')
            const base = file.startsWith('..') ? '' : 'docs/'
            const target = to ? to.replace(/^docs\//, '') : file
            if (to && !existsSync(base + to)) wrong.push(`${file}: ${href}`)
            else if (
                anchor &&
                !anchors(texts.get(target) ?? '').has(
                    decodeURIComponent(anchor)
                )
            )
                wrong.push(`${file}: ${href}`)
        }
    }
    assert.deepEqual(wrong, [])
    assert.deepEqual([...shown].sort(), Object.keys(tables).sort())
})

test('the documentation is in docs/ only', () => {
    const files = execFileSync(
        'git',
        ['ls-files', '-co', '--exclude-standard', '*.md', '*.mdx'],
        { encoding: 'utf8' }
    )
    const other = files
        .split('\n')
        .filter(
            (f) =>
                f &&
                existsSync(f) &&
                !/^(README\.md|docs\/\d-\w+\.mdx)$/.test(f)
        )
    assert.deepEqual(other, [])
})
