import { useCallback, useEffect, useState } from 'react'
import {
    controllerApi,
    type ControllerConfig,
    type ControllerLive
} from '@/lib/controller'

const POLL_MS = 100
/** The network of the desk comes up some seconds after its serial port. */
const RETRY_MS = 3000

/** Settings kept in the controller. With `live` also the raw sensors, for as long as the page is open. */
export function useController(connected: boolean, live = false) {
    const [config, setConfig] = useState<ControllerConfig | null>(null)
    const [state, setState] = useState<ControllerLive | null>(null)
    const [failed, setFailed] = useState(false)

    const reload = useCallback(async () => {
        try {
            setConfig(await controllerApi.config())
            setFailed(false)
        } catch (error) {
            console.warn('Controller settings:', error)
            setFailed(true)
        }
    }, [])

    useEffect(() => {
        if (!connected) return
        let stale = false
        let timer: ReturnType<typeof setTimeout>
        const ask = () =>
            controllerApi.config().then(
                (loaded) => {
                    if (stale) return
                    setConfig(loaded)
                    setFailed(false)
                },
                () => {
                    if (stale) return
                    setFailed(true)
                    timer = setTimeout(ask, RETRY_MS)
                }
            )
        ask()
        return () => {
            stale = true
            clearTimeout(timer)
            setConfig(null)
            setState(null)
            setFailed(false)
        }
    }, [connected])

    const reachable = config !== null
    useEffect(() => {
        if (!connected || !live || !reachable) return
        let stopped = false
        const poll = async () => {
            while (!stopped) {
                const next = await controllerApi.live().catch(() => null)
                if (stopped) return
                setState(next)
                await new Promise((r) => setTimeout(r, POLL_MS))
            }
        }
        poll()
        return () => {
            stopped = true
        }
    }, [connected, live, reachable])

    return { config, state, failed, reload }
}
