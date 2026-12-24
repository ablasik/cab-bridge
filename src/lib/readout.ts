import type { AxisMapping } from '@/types/profile'
import { getLanguage, type TextKey } from './i18n.ts'
import { travel } from './lever.ts'

const MAX = 16383
const CENTER = 8192

export interface Readout {
    /** A name as text, a word of the app as a key. */
    value: string | null
    word?: TextKey
    detail?: TextKey
    /** Number of the position and of all positions, for a lever that stops at each. */
    step?: { at: number; of: number }
}

/** What a lever says in the game. `raw` is 0 to 16383, or -1 without a calibrated lever. */
export function readLever(
    axis: AxisMapping | undefined,
    raw: number,
    emergency: boolean
): Readout {
    if (raw < 0) return { value: null, detail: 'Not calibrated' }
    if (emergency)
        return { value: null, word: 'Emergency', detail: 'Emergency braking' }

    const part = raw / MAX
    const labels = axis?.stepLabels ?? []
    if (labels.length > 1) {
        const at = Math.round(travel(axis?.neutral, part, 0, labels.length - 1))
        return { value: labels[at], step: { at, of: labels.length } }
    }
    // Only a lever that also brakes has a middle.
    if (!axis || (axis.outputMin < 0 && axis.offBelow === undefined)) {
        const percent = Math.round((Math.abs(raw - CENTER) / CENTER) * 100)
        const detail =
            Math.abs(raw - CENTER) <= 1
                ? 'Neutral'
                : raw > CENTER
                  ? 'Driving'
                  : 'Braking'
        return { value: `${percent} %`, detail }
    }
    const output =
        axis.offBelow === undefined
            ? travel(axis.neutral, part, axis.outputMin, axis.outputMax)
            : raw <= CENTER
              ? axis.outputMin
              : axis.offBelow +
                (part - 0.5) * 2 * (axis.outputMax - axis.offBelow)
    return {
        value:
            axis.steps > 0
                ? `${Math.round(output)}`
                : output.toLocaleString(getLanguage(), {
                      minimumFractionDigits: 1,
                      maximumFractionDigits: 1
                  })
    }
}

/** The picture that fits a position. */
export const frameAt = (raw: number, frames: number) =>
    Math.round((Math.max(raw < 0 ? CENTER : raw, 0) / MAX) * (frames - 1))
