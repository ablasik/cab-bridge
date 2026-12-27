import { useEffect, useState } from 'react'
import { MISSES, useController } from '@/hooks/use-controller'
import {
    controllerApi,
    DESK_LAYOUT,
    deskProblem,
    versionProblem
} from '@/lib/controller'

const CHECK_MS = 3000

type DeskProblem = ReturnType<typeof deskProblem>

/** What is wrong with the desk itself, or null. Checked rarely, it may run while driving. */
export function useDeskProblem(connected: boolean) {
    const { config, failed } = useController(connected)
    const [problem, setProblem] = useState<DeskProblem>(null)
    const isDesk = config?.layout === DESK_LAYOUT

    useEffect(() => {
        if (!isDesk) return
        let missed = 0
        const check = () =>
            controllerApi.live().then(
                (state) => {
                    missed = 0
                    setProblem(deskProblem(state))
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
