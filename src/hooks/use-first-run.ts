import { useEffect, useSyncExternalStore } from 'react'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { EMERGENCY_BUTTON, KNOB_AXIS } from '@/hooks/use-desk'
import {
    anyButtonPressed,
    firstUncalibrated,
    nextFirstRunStep
} from '@/lib/first-run'

const EVENT = 'first-run'
const KEYS = {
    hidden: 'first-run-hidden',
    buttons: 'first-run-buttons',
    done: 'first-run-done'
}
type Flag = keyof typeof KEYS

const read = (flag: Flag) => localStorage.getItem(KEYS[flag]) === '1'
export function setFirstRunFlag(flag: Flag) {
    if (read(flag)) return
    localStorage.setItem(KEYS[flag], '1')
    window.dispatchEvent(new Event(EVENT))
}
const snapshot = () =>
    (Object.keys(KEYS) as Flag[]).map((f) => +read(f)).join('')

/** What the first start has seen, kept across restarts. */
export function useFirstRunFlags() {
    const bits = useSyncExternalStore((notify) => {
        window.addEventListener(EVENT, notify)
        return () => window.removeEventListener(EVENT, notify)
    }, snapshot)
    return {
        hidden: bits[0] === '1',
        buttons: bits[1] === '1',
        done: bits[2] === '1'
    }
}

/** The step to show, or null when there is none. */
export function useFirstRunStep() {
    const store = useBridgeStore()
    const flags = useFirstRunFlags()
    const axes =
        store.activeProfile?.axes.filter((a) => a.index !== KNOB_AXIS) ?? []
    const uncalibrated = firstUncalibrated(axes, store.controllerState.axes)
    const step = nextFirstRunStep({
        receiving: store.receiving,
        mqttConnected: store.mqttConnected,
        hasVehicle: !!store.activeProfile,
        uncalibrated,
        buttonsPressed: flags.buttons
    })
    return { step, uncalibrated, flags }
}

/** Mounted for the whole session: a press on the Buttons page, or the last step, must not be lost. */
export function useFirstRunTracker() {
    const store = useBridgeStore()
    const { step } = useFirstRunStep()
    const pressed =
        store.receiving &&
        anyButtonPressed(store.controllerState.buttons, EMERGENCY_BUTTON)

    useEffect(() => {
        if (pressed) setFirstRunFlag('buttons')
        // After the first complete run the guide never returns, whatever is unplugged later.
        if (step === null) setFirstRunFlag('done')
    }, [pressed, step])
}
