import { Stage } from '@/components/stage'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useController } from '@/hooks/use-controller'
import { EMERGENCY_BUTTON, KNOB_AXIS, useIsDesk } from '@/hooks/use-desk'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { useT } from '@/lib/i18n'
import { readLever } from '@/lib/readout'
import { cn } from '@/lib/utils'
import { isButtonPressed } from '@/types/controller'
import { LeverPicture } from './lever-picture'
import { LeverSettings } from './lever-settings'

export function LeversPage() {
    const t = useT()
    const { serialConnected, controllerState, lever, openLever } =
        useBridgeStore()
    const { profile } = useProfileDraft()
    const controller = useController(serialConnected, true)
    const isDesk = useIsDesk()

    const axes = (profile?.axes ?? []).filter((a) => a.index !== KNOB_AXIS)
    const connected = (controller.config?.levers ?? []).flatMap((l, i) =>
        l.source === 0 ? [] : [i]
    )
    const indexes = [
        ...new Set([...axes.map((a) => a.index), ...connected])
    ].sort((a, b) => a - b)
    const index = indexes.includes(lever) ? lever : indexes[0]
    const nameOf = (i: number) =>
        axes.find((a) => a.index === i)?.name ?? t('Lever {n}', { n: i + 1 })

    if (index === undefined)
        return (
            <Stage className="grid h-full place-items-center">
                <p className="max-w-sm text-center text-muted-foreground">
                    {t(
                        'This vehicle has no levers. Add them in the profile editor, under Settings.'
                    )}
                </p>
            </Stage>
        )

    const axis = axes.find((a) => a.index === index)
    const config = controller.config?.levers[index]
    const twoEnds =
        config?.brake ??
        ((axis?.stepLabels.length ?? 0) > 1 && axis?.neutral === undefined)
    const raw = serialConnected ? (controllerState.axes[index] ?? -1) : -1
    const readout = readLever(
        axis,
        raw,
        isDesk && !twoEnds && isButtonPressed(controllerState, EMERGENCY_BUTTON)
    )

    return (
        <div className="grid h-full grid-cols-[minmax(0,1fr)_27.5rem]">
            <Stage>
                <div
                    role="group"
                    aria-label={t('Levers')}
                    className="absolute top-6 left-7 z-10 flex flex-wrap gap-1.5"
                >
                    {indexes.map((i) => (
                        <button
                            key={i}
                            type="button"
                            aria-pressed={i === index}
                            onClick={() => openLever(i)}
                            className={cn(
                                'rounded-md px-3.5 py-2 font-semibold outline-none focus-visible:ring-2 focus-visible:ring-ring',
                                i === index
                                    ? 'bg-card ring-[1.5px] ring-primary'
                                    : 'bg-card/55 hover:bg-card'
                            )}
                        >
                            {nameOf(i)}
                        </button>
                    ))}
                </div>
                <LeverPicture raw={raw} twoEnds={twoEnds} />
                <p className="absolute bottom-7 left-8">
                    <b className="block text-[44px] leading-tight font-semibold tracking-tight tabular-nums">
                        {readout.word
                            ? t(readout.word)
                            : (readout.value ?? '–')}
                    </b>
                    <span className="text-muted-foreground">
                        {!serialConnected
                            ? t('Desk not connected')
                            : readout.step
                              ? t('Position {n} of {total}', {
                                    n: readout.step.at + 1,
                                    total: readout.step.of
                                })
                              : readout.detail && t(readout.detail)}
                    </span>
                </p>
            </Stage>
            <aside className="min-h-0 overflow-auto border-l bg-card px-6.5 pt-6.5 pb-3">
                <h2 className="text-[26px] leading-tight font-semibold">
                    {nameOf(index)}
                </h2>
                <LeverSettings
                    key={index}
                    index={index}
                    axis={axis}
                    axes={axes}
                    twoEnds={twoEnds}
                    step={readout.step?.at}
                    controller={controller}
                />
            </aside>
        </div>
    )
}
