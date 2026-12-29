import { useCallback, useState } from 'react'
import { Setting } from '@/components/stage'
import { Input } from '@/components/ui/input'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { lampColor } from '@/lib/colors'
import {
    allFunctions,
    assignButton,
    assignLamp,
    functionKey
} from '@/lib/functions'
import { useT } from '@/lib/i18n'
import { cn } from '@/lib/utils'

export function ButtonSettings({
    index,
    name,
    nameOf,
    lamps
}: {
    index: number
    name: string
    nameOf: (index: number) => string
    /** Whether the buttons of this controller have lamps. */
    lamps: boolean
}) {
    const t = useT()
    const { profile, change } = useProfileDraft()
    const [search, setSearch] = useState('')
    if (!profile) return null

    const current = profile.buttons.find((b) => b.index === index)
    const wanted = search.trim().toLowerCase()
    const found = allFunctions(profile)
        .filter((f) => f.name.toLowerCase().includes(wanted))
        .sort((a, b) => a.name.localeCompare(b.name))

    return (
        <>
            <div className="button-head">
                <h2 className="text-[26px] leading-tight font-semibold">
                    {name}
                </h2>
                <p className="text-muted-foreground">
                    {t('Pressing a button selects it here too.')}
                </p>
                {lamps && (
                    <Setting
                        title={t('Light')}
                        hint={t('Lights up together with:')}
                    >
                        <div className="flex flex-wrap gap-1.5">
                            {profile.leds.map((l) => {
                                const here = l.button === index
                                return (
                                    <button
                                        key={l.index}
                                        type="button"
                                        aria-pressed={here}
                                        onClick={() =>
                                            change((p) =>
                                                assignLamp(
                                                    p,
                                                    l.index,
                                                    here ? undefined : index
                                                )
                                            )
                                        }
                                        className={cn(
                                            'flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-sm outline-none hover:border-primary focus-visible:ring-2 focus-visible:ring-ring',
                                            here
                                                ? 'border-primary bg-accent font-semibold'
                                                : 'text-muted-foreground'
                                        )}
                                    >
                                        <span
                                            aria-hidden
                                            style={{
                                                background: lampColor(l.color)
                                            }}
                                            className="size-2.5 rounded-full border border-foreground/30"
                                        />
                                        {l.name}
                                    </button>
                                )
                            })}
                        </div>
                    </Setting>
                )}
                <h3
                    className={cn(
                        'border-t pt-5 text-base font-semibold',
                        !lamps && 'mt-4'
                    )}
                >
                    {t('What it does in the game')}
                </h3>
                <Input
                    type="search"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder={t('Search functions')}
                    aria-label={t('Search functions')}
                    className="my-2.5"
                />
            </div>
            <ul className="min-h-0 flex-1 overflow-auto">
                {found.map((f) => {
                    const key = functionKey(f)
                    const here = current && functionKey(current) === key
                    const others = profile.buttons.filter(
                        (b) => b.index !== index && functionKey(b) === key
                    )
                    return (
                        <Choice
                            key={key}
                            on={!!here}
                            note={others.map((b) => nameOf(b.index)).join(', ')}
                            onClick={() =>
                                change((p) => assignButton(p, index, f))
                            }
                        >
                            {f.name}
                        </Choice>
                    )
                })}
                {!wanted && (
                    <Choice
                        on={!current}
                        onClick={() =>
                            change((p) => assignButton(p, index, null))
                        }
                    >
                        {t('Not used')}
                    </Choice>
                )}
                {found.length === 0 && (
                    <li className="px-3 py-2.5 text-muted-foreground">
                        {t('There is no such function.')}
                    </li>
                )}
            </ul>
        </>
    )
}

function Choice({
    on,
    note,
    onClick,
    children
}: {
    on: boolean
    /** Other buttons that do the same. */
    note?: string
    onClick: () => void
    children: string
}) {
    // The list opens at the function the button has.
    const show = useCallback((element: HTMLButtonElement | null) => {
        if (element?.ariaPressed === 'true')
            element.scrollIntoView({ block: 'nearest' })
    }, [])
    return (
        <li>
            <button
                ref={show}
                type="button"
                aria-pressed={on}
                onClick={onClick}
                className={cn(
                    'flex w-full items-center justify-between gap-3 rounded-md px-3 py-2 text-left outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring',
                    on && 'bg-accent font-semibold hover:bg-accent'
                )}
            >
                {children}
                {note && (
                    <span className="max-w-[48%] text-right text-[13px] font-normal text-muted-foreground">
                        {note}
                    </span>
                )}
            </button>
        </li>
    )
}
