import type { ComponentProps, ComponentType } from 'react'
import { Suspense, lazy, useState } from 'react'
import { tables } from './data'
import { address } from './markdown'
import { Text } from './text'

const CHAPTERS = [
    ['1-desk', 'The desk', 'Size, power, limits, safety, licences'],
    ['2-build', 'Build', 'Printing, cables, first power-up, assembly'],
    ['3-parts', 'Parts', 'Counts, order numbers, shops, prices'],
    ['4-use', 'Use and repair', 'Settings, screen, faults, taking it apart'],
    [
        '5-electronics',
        'Electronics',
        'Every pin, every board, how to order them'
    ],
    ['6-design', 'Design', 'Why it is built this way, real levers, CAD'],
    ['7-software', 'Software', 'Commands, protocol, tests, this website'],
    ['8-simrail', 'SimRail', 'Every field the game takes and reports']
] as const

type Chapter = ComponentType<{ components: Record<string, unknown> }>
const pages = Object.fromEntries(
    Object.entries(
        import.meta.glob<{ default: Chapter }>('../../docs/*.mdx')
    ).map(([path, load]) => [
        path.replace(/^.*\/|\.mdx$/g, ''),
        lazy(async () => ({ default: (await load()).default }))
    ])
)

/** What the chapters use beside plain Markdown. */
const components = (chapter: string) => ({
    a: ({ href = '', children }: ComponentProps<'a'>) => (
        <a href={address(href, chapter)}>{children}</a>
    ),
    table: ({ children }: ComponentProps<'table'>) => (
        <div className="wide">
            <table>{children}</table>
        </div>
    ),
    Table: ({ name }: { name: string }) => {
        const blocks = tables[name]
        if (!blocks) throw Error(`no table "${name}"`)
        return blocks.map((block, i) =>
            typeof block === 'string' ? (
                <p key={i}>
                    <Text chapter={chapter}>{block}</Text>
                </p>
            ) : (
                <div key={i} className="wide">
                    <table>
                        <thead>
                            <tr>
                                {block.head.map((cell, c) => (
                                    <th key={c}>{cell}</th>
                                ))}
                            </tr>
                        </thead>
                        <tbody>
                            {block.rows.map((row, r) => (
                                <tr key={r}>
                                    {row.map((cell, c) => (
                                        <td key={c}>
                                            <Text chapter={chapter}>
                                                {cell}
                                            </Text>
                                        </td>
                                    ))}
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )
        )
    }
})
const shared = Object.fromEntries(CHAPTERS.map(([id]) => [id, components(id)]))

export function DocumentsPage({
    chapter,
    part
}: {
    chapter?: string
    part?: string
}) {
    const id = CHAPTERS.find(([c]) => c === chapter)?.[0] ?? '1-desk'
    const Page = pages[id]
    const [headings, setHeadings] = useState<[string, string][]>([])
    const place = part && decodeURIComponent(part)
    return (
        <main className="documents">
            <nav aria-label="Chapters">
                <ol>
                    {CHAPTERS.map(([c, name, about]) => (
                        <li key={c}>
                            <a
                                href={`#/documents/${c}`}
                                aria-current={c === id ? 'page' : undefined}
                            >
                                {name}
                                {c !== id && <small>{about}</small>}
                            </a>
                            {c === id && (
                                <ul>
                                    {headings.map(([h, text]) => (
                                        <li key={h}>
                                            <a href={`#/documents/${id}/${h}`}>
                                                {text}
                                            </a>
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </li>
                    ))}
                </ol>
            </nav>
            <Suspense fallback={<p className="wait">Loading</p>}>
                <article
                    key={`${id}/${place}`}
                    // Runs when the chapter is there.
                    ref={(article) => {
                        if (!article) return
                        const found = [...article.querySelectorAll('h2')]
                        const next = found.map((h): [string, string] => [
                            h.id,
                            h.innerText
                        ])
                        if (String(next) !== String(headings)) setHeadings(next)
                        const target = place && document.getElementById(place)
                        if (target) target.scrollIntoView()
                        else scrollTo(0, 0)
                    }}
                >
                    <Page components={shared[id]} />
                </article>
            </Suspense>
        </main>
    )
}
