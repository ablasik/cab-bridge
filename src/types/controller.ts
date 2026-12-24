/** Eight levers and the headlight knob of the desk. */
export const MAX_AXES = 9
export const MAX_BUTTONS = 64

export interface ControllerState {
    /** 0 to 16383, or -1 for a lever that is not there or not calibrated. */
    axes: number[]
    /** Bit per button as hexadecimal text: a number holds only 53 bits. */
    buttons: string
    timestamp: number
}

export const DEFAULT_CONTROLLER_STATE: ControllerState = {
    axes: Array(MAX_AXES).fill(-1),
    buttons: '0',
    timestamp: 0
}

export function isButtonPressed(
    state: ControllerState,
    index: number
): boolean {
    const { buttons } = state
    const digit = parseInt(
        buttons[buttons.length - 1 - (index >> 2)] ?? '0',
        16
    )
    return ((digit >> (index & 3)) & 1) === 1
}
