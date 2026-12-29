// The little of Markdown that a step of the guide or a cell of a table uses. Whole chapters go through MDX.
const REPO = 'https://github.com/ablasik/dragon-bridge/blob/master/'

export type Inline =
    | string
    | { kind: 'strong' | 'code'; text: string }
    | { kind: 'link'; text: string; href: string }

/** Where a link of a chapter in docs/ leads: to a chapter on this site, or to a file on GitHub. */
export function address(href: string, chapter: string) {
    if (/^(https?|mailto):/.test(href)) return href
    const [, page, place] = /^(?:(\d-\w+)\.mdx)?(?:#(.*))?$/.exec(href) ?? []
    if (page || place)
        return `#/documents/${page ?? chapter}${place ? `/${place}` : ''}`
    return new URL(href, `${REPO}docs/`).href
}

export function inline(text: string, chapter = '2-build'): Inline[] {
    const out: Inline[] = []
    let last = 0
    for (const m of text.matchAll(
        /\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\(([^)]+)\)/g
    )) {
        if (m.index > last) out.push(text.slice(last, m.index))
        if (m[1]) out.push({ kind: 'strong', text: plain(m[1]) })
        else if (m[2]) out.push({ kind: 'code', text: m[2] })
        else
            out.push({
                kind: 'link',
                text: plain(m[3]),
                href: address(m[4], chapter)
            })
        last = m.index + m[0].length
    }
    if (last < text.length) out.push(text.slice(last))
    return out
}

export const plain = (text: string) =>
    text.replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').replace(/\*\*|`/g, '')

type Grid = { head: string[]; rows: string[][] }
/** docs/tables.json, written by hardware/platform/docs.py. */
export type Tables = Record<string, (string | Grid)[]>

/** Rows of the first table with this name. */
export function table(tables: Tables, name: string) {
    const found = tables[name]?.find((block) => typeof block !== 'string')
    if (!found) throw Error(`no table "${name}"`)
    return found.rows
}

export type Section = { title: string; intro: string[]; steps: string[] }

/** The chapters of a document, each with its numbered steps. Lines below a step belong to it. */
export function sections(markdown: string): Section[] {
    return markdown
        .split(/^## /m)
        .slice(1)
        .map((block) => {
            const [title, ...lines] = block.split('\n')
            const section: Section = { title, intro: [], steps: [] }
            for (const raw of lines) {
                const line = raw.trim()
                if (!line || line.startsWith('<') || line.startsWith('|'))
                    continue
                const step = /^\d+\. (.*)$/.exec(raw)
                if (step) section.steps.push(step[1])
                else if (section.steps.length) {
                    // A line that ends inside a sentence goes on in the next one.
                    const last = section.steps.length - 1
                    const text = section.steps[last]
                    section.steps[last] =
                        text + (/[.:]\**$/.test(text) ? '\n' : ' ') + line
                } else section.intro.push(line.replace(/^- /, ''))
            }
            return section
        })
}
