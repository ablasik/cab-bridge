/** The steps from a new install to the first drive, in the order they are done. */
export const FIRST_RUN_STEPS = [
    'desk',
    'game',
    'vehicle',
    'levers',
    'buttons'
] as const
export type FirstRunStep = (typeof FIRST_RUN_STEPS)[number]

export interface FirstRunInput {
    /** Frames come in from the desk, over USB or Wi-Fi. */
    receiving: boolean
    mqttConnected: boolean
    hasVehicle: boolean
    /** Lever that has no position yet, or null. */
    uncalibrated: number | null
    /** A button was pressed at least once. */
    buttonsPressed: boolean
}

/** The first step that is not done, or null when the desk is ready to drive. */
export function nextFirstRunStep(s: FirstRunInput): FirstRunStep | null {
    if (!s.receiving) return 'desk'
    if (!s.mqttConnected) return 'game'
    if (!s.hasVehicle) return 'vehicle'
    if (s.uncalibrated !== null) return 'levers'
    if (!s.buttonsPressed) return 'buttons'
    return null
}

/** First lever of the vehicle without a position (-1), or null. */
export function firstUncalibrated(
    axes: { index: number }[],
    positions: number[]
): number | null {
    return axes.find((a) => (positions[a.index] ?? -1) < 0)?.index ?? null
}

/** Whether a button is down, not counting `ignore` (the desk sets that bit by a lever's end zone). */
export function anyButtonPressed(hex: string, ignore: number): boolean {
    const at = hex.length - 1 - (ignore >> 2)
    return [...hex].some((digit, i) => {
        const bits = parseInt(digit, 16) || 0
        return (i === at ? bits & ~(1 << (ignore & 3)) : bits) !== 0
    })
}
