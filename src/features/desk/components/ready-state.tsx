import { useEffect, useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useDeskProblem } from '@/hooks/use-desk-problem'
import { tMessage, useT, type TextKey } from '@/lib/i18n'
import { unreported } from '@/lib/signals'
import { api } from '@/lib/tauri'

interface Step {
    text: TextKey
    action?: { label: TextKey; run: () => void | Promise<void> }
}

/** The game repeats what it knows right after the connection, so after a minute a lamp is not late any more. */
const REPORTED_MS = 60_000

/** A lamp whose topic SimRail renamed would stay dark without a word. */
function MissingSignals() {
    const t = useT()
    const { activeProfile, mqttConnected, simulatorState } = useBridgeStore()
    const playing = mqttConnected && simulatorState.timestamp > 0
    const profile = activeProfile?.name
    const [waited, setWaited] = useState(false)
    useEffect(() => {
        if (!playing) return
        const timer = setTimeout(() => setWaited(true), REPORTED_MS)
        return () => {
            clearTimeout(timer)
            setWaited(false)
        }
    }, [playing, profile])
    const names =
        waited && activeProfile ? unreported(activeProfile, simulatorState) : []
    if (!names.length) return null
    return (
        <p className="mt-2 text-sm text-muted-foreground">
            {t(
                'Not reported by the game so far: {names}. That is right for a vehicle without them. Otherwise SimRail may have renamed them, and these lamps and gauges stay dark.',
                { names: names.join(', ') }
            )}
        </p>
    )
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
                text: 'Plug the charger into POWER and the computer into DATA. The screen of the desk lights up.',
                action: { label: 'Connect', run: connect }
            }
        const oldFirmware: Step = {
            text: 'The desk has an older firmware than this DragonBridge. Update it: Settings, Modules, Wi-Fi and updates.',
            action: {
                label: 'Settings',
                run: () => store.setPage('settings')
            }
        }
        if (!store.receiving && problem === 'oldFirmware') return oldFirmware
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
                text: 'Start SimRail and turn on External input in its control options. It connects once you sit in the cab. Turned on during a ride, it works from the next session.'
            }
        if (typeof problem === 'object' && problem)
            return {
                text: 'The motor of a lever does not work. The lever does, but it may not spring back by itself.',
                action: {
                    label: 'Show',
                    run: () => store.openLever(problem.motor)
                }
            }
        const { gauges, leds } = store.activeProfile
        if (!store.simulatorState.timestamp && gauges.length + leds.length)
            return {
                text: 'Connected, but the game has not sent a value yet. If this stays while you drive, another program uses port 1883, such as Mosquitto.'
            }
        if (problem === 'unreachable')
            return {
                text: 'You can drive, but the desk cannot report its faults here. Windows 10 has no driver for its USB network: connect over Wi-Fi to see them.'
            }
        if (problem === 'oldFirmware') return oldFirmware
        if (problem === 'oldApp')
            return {
                text: 'You can drive, but the desk has a newer firmware than this DragonBridge. Get the newer DragonBridge.'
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
            <MissingSignals />
        </div>
    )
}
