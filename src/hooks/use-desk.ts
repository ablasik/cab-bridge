import { useBridgeStore } from '@/hooks/use-bridge-store'
import { MAX_AXES } from '@/types/controller'

/** Bit the desk sets while a lever is pushed into its emergency zone. */
export const EMERGENCY_BUTTON = 9
/** The headlight knob comes after the levers. */
export const KNOB_AXIS = MAX_AXES - 1

/** Whether to draw the modular desk. Any other controller has three levers and its own buttons. */
export function useIsDesk(): boolean {
    const { serialConnected, controllerState, activeProfile } = useBridgeStore()
    if (serialConnected) return controllerState.axes.length === MAX_AXES
    return activeProfile?.axes.some((a) => a.index === KNOB_AXIS) ?? true
}
