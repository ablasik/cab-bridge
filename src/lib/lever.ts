/** The same travel as LeverConfig in src-firmware/firmware/lever.h, to draw it. */
export interface LeverTravel {
    source: number
    /** Bits of the stored positions: 1 low end, 2 neutral, 4 high end. */
    points: number
    low: number
    neutral: number
    high: number
}

const LOW = 1
const NEUTRAL = 2
const HIGH = 4
/** This source is a magnet, whose angle wraps at 4096. The encoder of a lever module does not. */
const ANGLE = 4

function way(lever: LeverTravel, to: number): number {
    const d = to - lever.low
    if (lever.source !== ANGLE) return d
    return d > 2048 ? d - 4096 : d < -2048 ? d + 4096 : d
}

/** Place of a raw sensor value on the way from the low end (0) to the high end (1). */
export function place(lever: LeverTravel, raw: number): number | null {
    const span = way(lever, lever.high)
    if (!isCalibrated(lever) || span === 0) return null
    return Math.min(Math.max(way(lever, raw) / span, 0), 1)
}

export const hasPoint = (
    lever: LeverTravel,
    point: 'low' | 'neutral' | 'high'
) => (lever.points & { low: LOW, neutral: NEUTRAL, high: HIGH }[point]) !== 0

export const isCalibrated = (lever: LeverTravel) =>
    hasPoint(lever, 'low') && hasPoint(lever, 'high')

/** The positions of a stepped lever have to rise or fall. Null when they do not. */
export function stepHysteresis(captured: number[]): number | null {
    const gaps = captured.slice(1).map((v, i) => v - captured[i])
    if (gaps.length === 0) return null
    const oneWay = gaps.every((g) => g > 0) || gaps.every((g) => g < 0)
    return oneWay ? Math.floor(Math.min(...gaps.map(Math.abs)) / 3) : null
}

/** The same way as `travel` in src-tauri/src/models/axis_mapping.rs. */
export function travel(
    neutral: number | undefined,
    part: number,
    from: number,
    to: number
) {
    if (neutral === undefined) return from + part * (to - from)
    return part < 0.5
        ? from + part * 2 * (neutral - from)
        : neutral + (part - 0.5) * 2 * (to - neutral)
}
