import { lazy, useEffect, useMemo, useState } from 'react'
import { guide } from './data'
import { counted, nameOf } from './names'
import { CHAPTERS, scene } from './steps'
import { Text } from './text'
import { useRemembered } from './use-remembered'

const Scene = lazy(() => import('./scene'))
const TITLES = CHAPTERS.map((c) => c.section.replace(/ \(.*/, ''))
const ORDER = CHAPTERS.flatMap((c, i) => c.steps.map((_, k) => [i, k] as const))

export function GuidePage({ place }: { place?: string }) {
    const [a, b] = (place ?? '1-1').split('-').map(Number)
    const found = ORDER.findIndex(([c, s]) => c === a - 1 && s === b - 1)
    const at = Math.max(0, found)
    const [chapter, step] = ORDER[at]
    const go = (to: number) => {
        const next = ORDER[to]
        if (next) location.hash = `#/guide/${next[0] + 1}-${next[1] + 1}`
    }
    const [done, setDone] = useRemembered<Record<string, boolean>>('guide', {})
    const [copies, setCopies] = useState(new Map<string, number>())
    const [again, setAgain] = useState(0)
    const [picked, setPicked] = useState<{ id: string; name: string } | null>(
        null
    )
    const section = guide.find((s) => s.title === CHAPTERS[chapter].section)!
    const text = section.steps[step]
    const { view, through } = CHAPTERS[chapter].steps[step]
    const fresh = useMemo(
        () =>
            counted(
                scene([...copies.keys()], chapter, step).coming.keys(),
                copies
            ),
        [copies, chapter, step]
    )
    const id = `${chapter + 1}-${step + 1}`

    // On a phone the chapters are one row that scrolls sideways.
    useEffect(() => {
        const now = document.querySelector('.guide > nav [aria-current]')
        now?.scrollIntoView({ block: 'nearest', inline: 'center' })
    }, [chapter])

    useEffect(() => {
        const key = (e: KeyboardEvent) => {
            if (e.target instanceof HTMLInputElement || e.metaKey || e.ctrlKey)
                return
            if (e.key === 'ArrowRight') go(at + 1)
            if (e.key === 'ArrowLeft') go(at - 1)
        }
        addEventListener('keydown', key)
        return () => removeEventListener('keydown', key)
    }, [at])

    return (
        <main className="guide">
            <nav aria-label="Chapters">
                <ol>
                    {TITLES.map((title, c) => {
                        const steps = CHAPTERS[c].steps
                        const ready = steps.filter(
                            (_, s) => done[`${c + 1}-${s + 1}`]
                        ).length
                        return (
                            <li key={title}>
                                <a
                                    href={`#/guide/${c + 1}-1`}
                                    aria-current={c === chapter || undefined}
                                >
                                    {title}
                                    <small>
                                        {ready}/{steps.length}
                                    </small>
                                </a>
                            </li>
                        )
                    })}
                </ol>
            </nav>
            <section className="stage" aria-label="3D view">
                <Scene
                    label={`${TITLES[chapter]}, step ${step + 1}`}
                    turn={`${id}/${again}`}
                    view={view}
                    through={through}
                    show={(all, n) => {
                        if (n.size !== copies.size)
                            queueMicrotask(() => setCopies(n))
                        return scene(all, chapter, step)
                    }}
                    onPick={(n) =>
                        setPicked(n ? { id, name: nameOf(n) } : null)
                    }
                />
                <p className="hint" aria-live="polite">
                    {(picked?.id === id && picked.name) ||
                        'Drag to turn. Click a part for its name.'}
                </p>
                <button className="again" onClick={() => setAgain(again + 1)}>
                    Show again
                </button>
            </section>
            <article className="step">
                <p className="count">
                    {TITLES[chapter]}, step {step + 1} of{' '}
                    {CHAPTERS[chapter].steps.length}
                </p>
                {step === 0 &&
                    section.intro.map((line) => (
                        <p key={line} className="intro">
                            <Text>{line}</Text>
                        </p>
                    ))}
                {text.split('\n').map((line) => (
                    <p key={line}>
                        <Text>{line}</Text>
                    </p>
                ))}
                {fresh.length > 0 && (
                    <>
                        <h2>In this step</h2>
                        <ul className="parts">
                            {fresh.map(([name, n]) => (
                                <li key={name}>
                                    <b>{n}×</b> {name}
                                </li>
                            ))}
                        </ul>
                    </>
                )}
                <label className="tick">
                    <input
                        type="checkbox"
                        checked={!!done[id]}
                        onChange={(e) =>
                            setDone({ ...done, [id]: e.target.checked })
                        }
                    />
                    Done
                </label>
                <div className="pager">
                    <button disabled={at === 0} onClick={() => go(at - 1)}>
                        Back
                    </button>
                    <button
                        className="main"
                        disabled={at === ORDER.length - 1}
                        onClick={() => go(at + 1)}
                    >
                        Next step
                    </button>
                </div>
            </article>
        </main>
    )
}
