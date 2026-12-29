import { cruiseFromStop, cruiseTravel } from '@/lib/lever'
import { useState } from 'react'
import { Tuning } from '@/features/twin/tools'
import type { Twin } from '@/features/twin/twin-page'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { EMERGENCY_BUTTON, KNOB_AXIS, useIsDesk } from '@/hooks/use-desk'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { useT } from '@/lib/i18n'
import { readLever } from '@/lib/readout'
import { cn } from '@/lib/utils'
import { isButtonPressed } from '@/types/controller'
import { LeverPicture } from './lever-picture'
import { LeverSettings } from './lever-settings'

export function useLevers(twin: Twin) {
    const t = useT()
    const { serialConnected, controllerState, lever, openLever } =
        useBridgeStore()
    const { profile } = useProfileDraft()
    const controller = twin.controller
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

    const axis = axes.find((a) => a.index === index)
    const config = controller.config?.levers[index]
    const twoEnds =
        config?.brake ??
        ((axis?.stepLabels.length ?? 0) > 1 && axis?.neutral === undefined)
    const raw = serialConnected ? (controllerState.axes[index] ?? -1) : -1
    const cruise = config && cruiseFromStop(config)
    const off = axis?.offBelow !== undefined && raw >= 0 && raw <= 8192
    const encoder = twin.positions[twin.indices.indexOf(index)]
    const visual = cruise
        ? encoder == null
            ? cruiseTravel(raw)
            : Math.round(encoder * 16383)
        : raw
    const readout = readLever(
        axis,
        raw,
        isDesk &&
            !twoEnds &&
            !cruise &&
            isButtonPressed(controllerState, EMERGENCY_BUTTON)
    )

    return {
        controller,
        axes,
        indexes,
        index,
        axis,
        nameOf,
        twoEnds,
        readout,
        off,
        raw: visual,
        openLever,
        isDesk
    }
}
type LeverData = ReturnType<typeof useLevers>
export function LeverView({ levers }: { levers: LeverData }) {
    return <LeverPicture raw={levers.raw} twoEnds={levers.twoEnds} />
}
export function LeversPage({
    levers,
    twin
}: {
    levers: LeverData
    twin: Twin
}) {
    const {
        index,
        indexes,
        axis,
        nameOf,
        twoEnds,
        readout,
        openLever,
        axes,
        controller,
        isDesk
    } = levers
    const t = useT()
    const { calibrating } = useBridgeStore()
    const [tab, setTab] = useState<'Assignment' | 'Haptics' | 'Calibration'>(
        calibrating ? 'Calibration' : 'Assignment'
    )
    const side = twin.indices.indexOf(index)
    const canTune = side !== -1 && isDesk
    const current = !canTune && tab === 'Haptics' ? 'Assignment' : tab
    if (index === undefined)
        return (
            <p className="text-muted-foreground">
                {t(
                    'This vehicle has no levers. Add them in the profile editor, under Settings.'
                )}
            </p>
        )
    return (
        <>
            <h2>{nameOf(index)}</h2>
            {indexes.length > 2 && (
                <div
                    role="group"
                    aria-label={t('Levers')}
                    className="mt-4 flex flex-wrap gap-1"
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
            )}
            <div className="tab-strip" aria-label={t('Levers')} role="group">
                {(['Assignment', 'Haptics', 'Calibration'] as const).map(
                    (label) =>
                        label === 'Haptics' && !canTune ? null : (
                            <button
                                key={label}
                                type="button"
                                aria-pressed={current === label}
                                onClick={() => setTab(label)}
                            >
                                {t(label)}
                            </button>
                        )
                )}
            </div>
            <div className="my-4 grid gap-2">
                <div className="flex items-center justify-between gap-3 text-sm">
                    <span>{t('Position')}</span>
                    <strong className="tabular-nums text-warning">
                        {levers.off
                            ? t('Off')
                            : readout.word
                              ? t(readout.word)
                              : (readout.value ?? '—')}
                    </strong>
                </div>
                <progress
                    aria-label={t('Position')}
                    className="h-2 w-full accent-live"
                    max={16383}
                    value={Math.max(0, levers.raw)}
                />
                <small className="text-muted-foreground">
                    {levers.raw < 0
                        ? t('No desk frames')
                        : readout.step
                          ? t('Position {n} of {total}', {
                                n: readout.step.at + 1,
                                total: readout.step.of
                            })
                          : readout.detail && t(readout.detail)}
                </small>
            </div>
            {current === 'Haptics' ? (
                <div className="grid gap-3 text-sm">
                    <Tuning
                        key={
                            index +
                            '-' +
                            twin.tools.config?.levers[index]?.source
                        }
                        onCalibrate={() => setTab('Calibration')}
                        side={side}
                        {...twin.tools}
                    />
                </div>
            ) : (
                <LeverSettings
                    calibration={current === 'Calibration'}
                    key={index}
                    index={index}
                    axis={axis}
                    axes={axes}
                    twoEnds={twoEnds}
                    step={readout.step?.at}
                    controller={controller}
                />
            )}
        </>
    )
}
