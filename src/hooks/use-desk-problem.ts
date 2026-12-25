import { useEffect, useState } from 'react'
import { MISSES, useController } from '@/hooks/use-controller'
import {
    controllerApi,
    DESK_LAYOUT,
    LEVER_STATUS,
    motorNeedsHelp,
    versionProblem
} from '@/lib/controller'

const CHECK_MS = 3000

type DeskProblem =
    | 'weakCharger'
    | 'weakChargerMotors'
    | 'powerBoard'
    | 'unreachable'
    | 'oldFirmware'
    | 'oldApp'
    | { calibrate: number }
    | { motor: number }

/** What is wrong with the desk itself, or null. Checked rarely, it may run while driving. */
export function useDeskProblem(connected: boolean) {
    const { config, failed } = useController(connected)
    const [problem, setProblem] = useState<DeskProblem | null>(null)
    const isDesk = config?.layout === DESK_LAYOUT

    useEffect(() => {
        if (!isDesk) return
        let missed = 0
        const check = () =>
            controllerApi.live().then(
                (state) => {
                    missed = 0
                    const lever = state.levers.findIndex(
                        (l) => l.status === LEVER_STATUS.notCalibrated
                    )
                    if (!state.powerBoard) setProblem('powerBoard')
                    else if (!state.lampSupply)
                        setProblem(
                            state.levers.some(motorNeedsHelp)
                                ? 'weakChargerMotors'
                                : 'weakCharger'
                        )
                    else if (lever >= 0) setProblem({ calibrate: lever })
                    else {
                        const motor = state.levers.findIndex(motorNeedsHelp)
                        setProblem(motor < 0 ? null : { motor })
                    }
                },
                () => {
                    if (++missed >= MISSES) setProblem(null)
                }
            )
        check()
        const timer = setInterval(check, CHECK_MS)
        return () => {
            clearInterval(timer)
            setProblem(null)
        }
    }, [isDesk])

    if (connected && failed) return 'unreachable'
    return problem ?? (config && versionProblem(config.version))
}
