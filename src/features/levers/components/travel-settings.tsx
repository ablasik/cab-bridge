import { CheckIcon } from 'lucide-react'
import { Setting } from '@/components/stage'
import { Button } from '@/components/ui/button'
import type { LeverConfig, LeverPoint } from '@/lib/controller'
import { useT, type TextKey } from '@/lib/i18n'
import {
    cruiseFromStop,
    manualDrive,
    isCalibrated,
    centeredDrive,
    hasPoint,
    place
} from '@/lib/lever'

const NEUTRAL_POINTS: [LeverPoint, TextKey, TextKey][] = [
    ['low', 'Brake, to the stop', 'Emergency brake'],
    ['neutral', 'Neutral', 'Neutral'],
    ['high', 'Throttle, to the stop', 'Full throttle']
]
const CRUISE_POINTS: [LeverPoint, TextKey, TextKey][] = [
    ['low', 'Off', 'Off'],
    ['high', 'Maximum', 'Maximum']
]
const END_POINTS: [LeverPoint, TextKey, TextKey][] = [
    ['low', 'Brake released', 'Brake released'],
    ['high', 'Emergency brake', 'Emergency brake']
]

/** The range of a lever: a live picture of the travel, and a button for each position to store. */
export function TravelSettings({
    lever,
    raw,
    onStore
}: {
    lever: LeverConfig
    raw: number | undefined
    onStore: (point: LeverPoint) => void
}) {
    const t = useT()
    const automatic = centeredDrive(lever)
    const cruise = cruiseFromStop(lever)
    const manual = manualDrive(lever)
    const points = lever.brake
        ? END_POINTS
        : cruise
          ? CRUISE_POINTS
          : automatic
            ? NEUTRAL_POINTS.filter(([point]) => point !== 'neutral')
            : NEUTRAL_POINTS
    const at = raw === undefined ? null : place(lever, raw)
    const middle =
        !lever.brake && !cruise && hasPoint(lever, 'neutral')
            ? place(lever, lever.neutral)
            : null
    const from = middle ?? 0

    return (
        <Setting
            title={t('Range')}
            hint={t(
                cruise
                    ? 'Store both end stops. Cruise control is off at the low stop.'
                    : automatic
                      ? 'Store both end stops. The desk calculates neutral from their midpoint.'
                      : manual
                        ? 'Store both end stops first, then store neutral at the detent.'
                        : 'Move the lever to a position and click to store it.'
            )}
        >
            <div
                aria-hidden
                className="relative h-8.5 overflow-hidden rounded-md bg-track"
            >
                {at !== null && (
                    <Part
                        left={Math.min(from, at)}
                        width={Math.abs(at - from)}
                        className="bg-live"
                    />
                )}
                {middle !== null && (
                    <>
                        <Part
                            left={middle - lever.zone / 100}
                            width={lever.zone / 50}
                            className="bg-input"
                        />
                        <Part
                            left={0}
                            width={(lever.emergency / 100) * 0.6}
                            className="bg-destructive"
                        />
                    </>
                )}
                {at !== null && (
                    <span
                        style={{ left: `${at * 100}%` }}
                        className="absolute inset-y-0 w-1 -translate-x-1/2 bg-foreground"
                    />
                )}
            </div>
            <div
                aria-hidden
                className="relative mt-1.5 mb-3.5 flex justify-between text-[13px] text-muted-foreground"
            >
                <span>{t(points[0][2])}</span>
                <span>{t(points[points.length - 1][2])}</span>
            </div>
            <div className="flex gap-2">
                {points.map(([point, label]) => (
                    <Button
                        key={point}
                        variant="outline"
                        className="h-auto min-h-9 flex-1 px-1 whitespace-normal"
                        disabled={
                            manual &&
                            point === 'neutral' &&
                            !isCalibrated(lever)
                        }
                        onClick={() => onStore(point)}
                    >
                        {t(label)}
                        {hasPoint(lever, point) && (
                            <CheckIcon
                                aria-label={t('stored')}
                                className="text-success"
                            />
                        )}
                    </Button>
                ))}
            </div>
        </Setting>
    )
}

function Part({
    left,
    width,
    className
}: {
    left: number
    width: number
    className: string
}) {
    return (
        <span
            style={{ left: `${left * 100}%`, width: `${width * 100}%` }}
            className={`absolute inset-y-0 ${className}`}
        />
    )
}
