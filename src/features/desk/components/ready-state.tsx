import { useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useDeskProblem } from '@/hooks/use-desk-problem'
import { tMessage, useT, type TextKey } from '@/lib/i18n'
import { api } from '@/lib/tauri'

interface Step {
    text: TextKey
    action?: { label: TextKey; run: () => void | Promise<void> }
}

/** The one thing that is missing before you can drive, with a button that does it. */
export function ReadyState() {
    const t = useT()
    const store = useBridgeStore()
    const [busy, setBusy] = useState(false)
    const problem = useDeskProblem(store.serialConnected)

    /** Take the port used last time, or the only one there is. */
    const connect = async () => {
        const [last, ports, found] = await Promise.all([
            api.getLastSerial(),
            api.listSerialPorts(),
            api.findController()
        ])
        // Windows gives the desk another number after a change of its USB functions.
        const known =
            last && (last.port.includes('.') || ports.includes(last.port))
        const port = found ?? (known ? last.port : null)
        if (port) await store.serialConnect(port, 115200)
        else store.setPage('settings')
    }

    const nextStep = (): Step => {
        if (store.reconnecting)
            return {
                text: 'Looking for the desk again.',
                action: { label: 'Stop', run: store.serialDisconnect }
            }
        if (!store.serialConnected)
            return {
                text: 'Plug in the desk to start.',
                action: { label: 'Connect', run: connect }
            }
        if (!store.receiving)
            return {
                text: 'The desk sends nothing. Unplug it and plug it in again, or choose another port.',
                action: {
                    label: 'Settings',
                    run: () => store.setPage('settings')
                }
            }
        if (!store.activeProfile)
            return { text: 'The list on the right has the vehicles.' }
        if (problem === 'powerBoard')
            return {
                text: 'The power board of the desk does not answer. Unplug the USB-C cable and plug it in again.'
            }
        if (problem === 'weakCharger')
            return {
                text: 'The button lamps need a USB-C charger with 20 V and 3 A (60 W or more).'
            }
        if (problem === 'weakChargerMotors')
            return {
                text: 'The motors of the levers need a USB-C charger with 20 V and 3 A (60 W or more), and so do the button lamps. Without its motor a lever may not spring back: it brakes or drives until you move it.'
            }
        if (store.driveHeld)
            return {
                text: 'Move the drive lever to zero. After that it gives power.'
            }
        const [drive] = store.activeProfile.axes
        if (drive && (store.controllerState.axes[drive.index] ?? -1) < 0)
            return {
                text: 'The drive lever is not calibrated yet.',
                action: {
                    label: 'Calibrate',
                    run: () => store.openLever(drive.index)
                }
            }
        if (typeof problem === 'object' && problem && 'calibrate' in problem)
            return {
                text: 'A lever is not calibrated yet.',
                action: {
                    label: 'Calibrate',
                    run: () => store.openLever(problem.calibrate)
                }
            }
        if (store.bridgeMode === 'Disabled')
            return {
                text: 'Nothing is sent to the game.',
                action: {
                    label: 'Turn on',
                    run: () => store.setBridgeMode('Mqtt')
                }
            }
        if (!store.mqttConnected)
            return {
                text: 'Start SimRail and turn on External input in its control options. Turned on during a ride, it works from the next session.'
            }
        if (typeof problem === 'object' && problem)
            return {
                text: 'The motor of a lever does not work. The lever does, but it may not spring back by itself.',
                action: {
                    label: 'Show',
                    run: () => store.openLever(problem.motor)
                }
            }
        return { text: 'All set. You can drive.' }
    }

    const { text, action } = nextStep()
    const run = async () => {
        setBusy(true)
        try {
            await action?.run()
        } catch (error) {
            toast.error(tMessage(String(error)))
        } finally {
            setBusy(false)
        }
    }

    return (
        <div role="status" className="mt-1">
            <p className="text-muted-foreground">{t(text)}</p>
            {action && (
                <Button className="mt-3" onClick={run} disabled={busy}>
                    {t(action.label)}
                </Button>
            )}
        </div>
    )
}
