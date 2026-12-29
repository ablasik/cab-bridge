import { useEffect, useState } from 'react'
import { useT, type TextKey } from '@/lib/i18n'

interface Entry {
    kind: 'npm' | 'crate' | 'arduino' | 'firmware'
    name: string
    version: string
    license: string
    texts: string[]
    decision?: string
    sources?: string[]
    note?: string
}
interface Licenses {
    entries: Entry[]
    texts: Record<string, string>
}

const GROUPS: { kinds: Entry['kind'][]; title: TextKey }[] = [
    { kinds: ['npm'], title: 'App: npm packages' },
    { kinds: ['crate'], title: 'App: Rust crates' },
    { kinds: ['arduino', 'firmware'], title: 'Firmware of the desk' }
]

/** Notices of everything in the installer and the firmware, from `pnpm run licenses`. */
export function LicensesView() {
    const t = useT()
    const [data, setData] = useState<Licenses | null>(null)

    // Large, so it is a chunk of its own, loaded when the list is opened.
    useEffect(() => {
        import('@/assets/licenses.json').then((m) =>
            setData(m.default as Licenses)
        )
    }, [])

    return (
        <div className="mt-3 max-h-[60vh] overflow-y-auto pr-1">
            <p className="text-sm text-muted-foreground">
                {t(
                    'Licence notices of the libraries in the installer and in the firmware.'
                )}
            </p>
            {data &&
                GROUPS.map(({ kinds, title }) => (
                    <section key={title} className="mt-4">
                        <h3 className="text-base font-semibold">{t(title)}</h3>
                        {data.entries
                            .filter((e) => kinds.includes(e.kind))
                            .map((e) => (
                                <details
                                    key={`${e.kind}${e.name}${e.version}`}
                                    className="border-b py-1.5"
                                >
                                    <summary className="cursor-pointer rounded px-2 py-1 text-sm [overflow-wrap:anywhere] hover:bg-accent">
                                        <span className="font-medium">
                                            {e.name}
                                        </span>{' '}
                                        <span className="text-muted-foreground">
                                            {e.version} · {e.license}
                                        </span>
                                    </summary>
                                    {e.decision && (
                                        <p className="mt-1 text-sm text-warning">
                                            {e.decision}
                                        </p>
                                    )}
                                    {e.note && (
                                        <p className="mt-1 text-sm text-muted-foreground">
                                            {e.note}
                                        </p>
                                    )}
                                    {e.sources?.map((url) => (
                                        <p
                                            key={url}
                                            className="mt-1 font-caption break-all text-muted-foreground select-text"
                                        >
                                            {url}
                                        </p>
                                    ))}
                                    {e.texts.map((id) => (
                                        <pre
                                            key={id}
                                            className="mt-1 rounded-md bg-muted p-3 font-mono [overflow-wrap:anywhere] font-caption whitespace-pre-wrap select-text"
                                        >
                                            {data.texts[id]}
                                        </pre>
                                    ))}
                                </details>
                            ))}
                    </section>
                ))}
        </div>
    )
}
