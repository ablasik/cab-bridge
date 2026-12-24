import { useEffect, useState } from 'react'
import { useController } from '@/hooks/use-controller'
import { controllerApi, DESK_LAYOUT, LEVER_STATUS } from '@/lib/controller'

const CHECK_MS = 3000

type DeskProblem = 'weakCharger' | 'powerBoard' | { calibrate: number }

/** What is wrong with the desk itself, or null. Checked rarely, it may run while driving. */
export function useDeskProblem(connected: boolean) {
    const { config } = useController(connected)
    const [problem, setProblem] = useState<DeskProblem | null>(null)
    const isDesk = config?.layout === DESK_LAYOUT

    useEffect(() => {
        if (!isDesk) return
        const check = () =>
            controllerApi.live().then(
                (state) => {
                    const lever = state.levers.findIndex(
                        (l) => l.status === LEVER_STATUS.notCalibrated
                    )
                    if (!state.powerBoard) setProblem('powerBoard')
                    else if (!state.lampSupply) setProblem('weakCharger')
                    else setProblem(lever < 0 ? null : { calibrate: lever })
                },
                () => setProblem(null)
            )
        check()
        const timer = setInterval(check, CHECK_MS)
        return () => {
            clearInterval(timer)
            setProblem(null)
        }
    }, [isDesk])

    return problem
}
