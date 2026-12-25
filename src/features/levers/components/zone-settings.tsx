import { useState } from 'react'
import { Setting } from '@/components/stage'
import { Slider } from '@/components/ui/slider'
import { Switch } from '@/components/ui/switch'
import type { LeverConfig } from '@/lib/controller'
import { useLanguage, useT } from '@/lib/i18n'
import { latestOnly } from '@/lib/latest-only'

/** The ridge of the desk lever, see src-firmware/README.md. */
const DEFAULT_EMERGENCY = 14.5

export function ZoneSettings({
    lever,
    desk,
    onChange
}: {
    lever: LeverConfig
    /** Only the desk has the emergency brake at the end of a lever. */
    desk: boolean
    onChange: (next: Partial<LeverConfig>) => Promise<void>
}) {
    const t = useT()
    const on = lever.emergency > 0

    return (
        <>
            <PercentSetting
                title={t('Neutral zone')}
                hint={t(
                    'As wide as the notch, so that power starts at its edge.'
                )}
                value={lever.zone}
                min={0}
                max={15}
                onCommit={(zone) => onChange({ zone })}
            />
            {desk && (
                <>
                    <Setting
                        title={t('Emergency brake at the end')}
                        hint={
                            on
                                ? undefined
                                : t(
                                      'The desk has no other emergency brake button.'
                                  )
                        }
                        aside={
                            <Switch
                                aria-label={t('Emergency brake at the end')}
                                checked={on}
                                onCheckedChange={(checked) =>
                                    onChange({
                                        emergency: checked
                                            ? DEFAULT_EMERGENCY
                                            : 0
                                    })
                                }
                            />
                        }
                    />
                    {on && (
                        <PercentSetting
                            title={t('Travel past full braking')}
                            hint={t(
                                'The emergency brake acts in the last 60 % of it.'
                            )}
                            value={lever.emergency}
                            min={3}
                            max={25}
                            onCommit={(emergency) => onChange({ emergency })}
                        />
                    )}
                </>
            )}
        </>
    )
}

function PercentSetting({
    title,
    hint,
    value,
    min,
    max,
    onCommit
}: {
    title: string
    hint?: string
    value: number
    min: number
    max: number
    onCommit: (value: number) => Promise<void>
}) {
    const language = useLanguage()
    /** While the slider moves, and until the desk has stored the value. */
    const [moved, setMoved] = useState<number | null>(null)
    const shown = moved ?? value
    // The desk refuses a change that was made before the last one was stored.
    const [commit] = useState(() =>
        latestOnly((store: () => Promise<void>) => store())
    )

    return (
        <Setting
            title={title}
            hint={hint}
            aside={
                <output className="font-semibold tabular-nums">
                    {shown.toLocaleString(language)} %
                </output>
            }
        >
            <Slider
                aria-label={title}
                value={[shown]}
                min={min}
                max={max}
                step={0.1}
                onValueChange={([v]) => setMoved(v)}
                onValueCommit={async ([v]) => {
                    if (await commit(() => onCommit(v))) setMoved(null)
                }}
            />
        </Setting>
    )
}
