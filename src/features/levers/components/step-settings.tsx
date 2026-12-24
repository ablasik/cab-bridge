import { useState } from 'react'
import { toast } from 'sonner'
import { Setting } from '@/components/stage'
import { Button } from '@/components/ui/button'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { tMessage, useT } from '@/lib/i18n'
import { stepHysteresis } from '@/lib/lever'
import { api } from '@/lib/tauri'
import { cn } from '@/lib/utils'
import type { AxisMapping } from '@/types/profile'

/** A lever that stops at every position. Its stops can be stored when they are not evenly spaced. */
export function StepSettings({
    axis,
    step
}: {
    axis: AxisMapping
    step: number | undefined
}) {
    const t = useT()
    const { rawAxes, serialConnected } = useBridgeStore()
    const [captured, setCaptured] = useState<number[] | null>(null)
    const labels = axis.stepLabels
    const raw = rawAxes[axis.index] ?? -1
    const lit = captured ? captured.length : step

    const save = async (thresholds: number[], hysteresis: number) => {
        try {
            // Everything but the stops stays as the controller sends it.
            await api.saveCalibration(
                axis.index,
                16383,
                0,
                8192,
                0,
                thresholds,
                hysteresis
            )
            toast.success(t('Positions stored'))
        } catch (error) {
            toast.error(tMessage(String(error)))
        }
        setCaptured(null)
    }

    const capture = () => {
        if (!captured) return
        const next = [...captured, raw]
        if (next.length < labels.length) return setCaptured(next)
        const hysteresis = stepHysteresis(next)
        if (hysteresis === null) {
            toast.error(
                t('The positions did not follow each other. Start again.')
            )
            setCaptured([])
        } else save(next, hysteresis)
    }

    return (
        <Setting
            title={t('Positions')}
            hint={
                captured
                    ? undefined
                    : t('Store them only when the lever and the game disagree.')
            }
        >
            <ol className="flex gap-1">
                {labels.map((label, i) => (
                    <li
                        key={label + i}
                        title={label}
                        className={cn(
                            'grid h-8.5 flex-1 place-items-center rounded-sm bg-track font-semibold',
                            i === lit && 'bg-live text-live-foreground'
                        )}
                    >
                        {i + 1}
                    </li>
                ))}
            </ol>
            {captured ? (
                <div className="mt-3.5 grid gap-3">
                    <p role="status">
                        {t('Move the lever to: {name}', {
                            name: labels[captured.length]
                        })}
                    </p>
                    <div className="flex gap-2">
                        <Button onClick={capture} disabled={raw < 0}>
                            {t('Store')}
                        </Button>
                        <Button
                            variant="outline"
                            onClick={() => setCaptured(null)}
                        >
                            {t('Cancel')}
                        </Button>
                    </div>
                </div>
            ) : (
                <div className="mt-3.5 flex gap-2">
                    <Button
                        variant="outline"
                        disabled={!serialConnected}
                        onClick={() => setCaptured([])}
                    >
                        {t('Store the positions')}
                    </Button>
                    <Button variant="ghost" onClick={() => save([], 0)}>
                        {t('Even spacing')}
                    </Button>
                </div>
            )}
        </Setting>
    )
}
