import { useProfileDraft } from '@/hooks/use-profile-draft'
import { useT } from '@/lib/i18n'
import { cn } from '@/lib/utils'

/** Buttons that are not in the picture: contacts of other modules, or the whole button panel. */
export function ExtraButtons({
    indexes,
    selected,
    pressed,
    fill,
    nameOf,
    onSelect
}: {
    indexes: number[]
    selected: number | undefined
    pressed: number[]
    /** Take the whole page, when there is no picture. */
    fill: boolean
    nameOf: (index: number) => string
    onSelect: (index: number) => void
}) {
    const t = useT()
    const { profile } = useProfileDraft()
    if (indexes.length === 0 && !fill) return null

    return (
        <div
            className={cn(
                'min-h-0 overflow-auto p-6',
                fill ? 'flex-1' : 'max-h-40 shrink-0'
            )}
        >
            <h2
                className={cn(
                    'mb-3 font-semibold',
                    fill && 'text-[26px] leading-tight'
                )}
            >
                {t(fill ? 'Buttons' : 'On other modules')}
            </h2>
            <ul className="grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-2">
                {indexes.map((i) => (
                    <li key={i}>
                        <button
                            type="button"
                            aria-pressed={selected === i}
                            onClick={() => onSelect(i)}
                            className={cn(
                                'w-full rounded-lg border bg-card px-3.5 py-2.5 text-left outline-none hover:border-primary focus-visible:ring-2 focus-visible:ring-ring',
                                selected === i && 'border-primary bg-accent',
                                pressed.includes(i) &&
                                    'bg-live text-live-foreground'
                            )}
                        >
                            <b className="block truncate font-semibold">
                                {profile?.buttons.find((b) => b.index === i)
                                    ?.name ?? t('Not used')}
                            </b>
                            <span className="text-[13px] opacity-75">
                                {nameOf(i)}
                            </span>
                        </button>
                    </li>
                ))}
            </ul>
        </div>
    )
}
