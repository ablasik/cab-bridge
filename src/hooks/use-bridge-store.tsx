import {
    createContext,
    useContext,
    useEffect,
    useRef,
    useState,
    useCallback,
    type ReactNode
} from 'react'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { toast } from 'sonner'
import { autoConnect } from '@/lib/auto-connect'
import { api, WIFI_PORT } from '@/lib/tauri'
import { MAX_AXES } from '@/types/controller'
import type { ControllerProfile, ProfileSummary } from '@/types/profile'
import type { ControllerState } from '@/types/controller'
import type { BridgeMode } from '@/types/bridge'
import type {
    ControllerStatePayload,
    SerialConnectionPayload,
    MqttConnectionPayload,
    SimulatorState,
    SimulatorStatePayload
} from '@/types/events'
import { DEFAULT_SIMULATOR_STATE } from '@/types/events'
import {
    applyLanguage,
    saveLanguage,
    t,
    tMessage,
    type Language
} from '@/lib/i18n'

// ── Constants ────────────────────────────────────────────────────────

import type { Page } from '@/lib/navigation'
export type { Page } from '@/lib/navigation'
/** The controller sends 125 frames a second. */
const SILENCE_MS = 1500
/** -1 is a lever without a position. */
const DEFAULT_RAW_AXES: number[] = Array(MAX_AXES).fill(-1)

const defaultState: ControllerState = {
    axes: DEFAULT_RAW_AXES,
    buttons: '0',
    timestamp: 0
}

// ── Context ──────────────────────────────────────────────────────────

export type CurveStart = {
    side: number
    feel: number
    strength: number
    damping: number
    origin: Page
}
export interface BridgeState {
    curveStart: CurveStart
    openCurve: (start: CurveStart) => void
    activeProfile: ControllerProfile | null
    profiles: ProfileSummary[]
    controllerState: ControllerState
    rawAxes: number[]
    driveHeld: boolean
    /** Frames come in. An open port alone may be another device. */
    receiving: boolean
    /** A lost connection is being looked for. */
    reconnecting: boolean
    serialConnected: boolean
    serialPort: string | null
    mqttConnected: boolean
    simulatorState: SimulatorState
    bridgeMode: BridgeMode
    page: Page
    /** Lever shown on the page of the levers. */
    lever: number
    commDrawerOpen: boolean
    setActiveProfile: (name: string) => Promise<void>
    /** Read the active profile again after the backend changed it. */
    reloadActive: () => Promise<void>
    refreshProfiles: () => Promise<void>
    setBridgeMode: (mode: BridgeMode) => Promise<void>
    changeLanguage: (language: Language) => Promise<void>
    serialConnect: (port: string, baud: number) => Promise<void>
    serialDisconnect: () => Promise<void>
    setPage: (page: Page) => Promise<void>
    /** A page with unsaved work can ask before it is left. */
    guardPage: (mayLeave: (() => Promise<boolean>) | null) => void
    mayLeavePage: () => Promise<boolean>
    editorProfile: string | null | undefined
    openEditor: (name?: string) => Promise<void>
    calibrating: boolean
    openLever: (lever: number, calibrate?: boolean) => void
    setCommDrawerOpen: (open: boolean) => void
}

const BridgeContext = createContext<BridgeState | null>(null)

export function useBridgeStore(): BridgeState {
    const ctx = useContext(BridgeContext)
    if (!ctx)
        throw new Error('useBridgeStore must be used within BridgeProvider')
    return ctx
}

// ── Helpers ──────────────────────────────────────────────────────────

/** Resolve a one-shot Tauri event listener with a timeout. */
function waitForEvent(event: string, timeoutMs: number): Promise<boolean> {
    return new Promise((resolve) => {
        let done = false
        const settle = (result: boolean) => {
            if (done) return
            done = true
            clearTimeout(timer)
            unsub.then((u) => u())
            resolve(result)
        }
        const timer = setTimeout(() => settle(false), timeoutMs)
        const unsub = listen(event, () => settle(true))
    })
}

// ── Provider ─────────────────────────────────────────────────────────

export function BridgeProvider({ children }: { children: ReactNode }) {
    const [activeProfile, setActiveProfileState] =
        useState<ControllerProfile | null>(null)
    const [profiles, setProfiles] = useState<ProfileSummary[]>([])
    const [displayState, setDisplayState] =
        useState<ControllerState>(defaultState)
    const [serialConnected, setSerialConnected] = useState(false)
    const [serialPort, setSerialPort] = useState<string | null>(null)
    const [mqttConnected, setMqttConnected] = useState(false)
    const [simulatorState, setSimulatorState] = useState<SimulatorState>(
        DEFAULT_SIMULATOR_STATE
    )
    const [bridgeMode, setBridgeModeState] = useState<BridgeMode>('Mqtt')
    const [page, showPage] = useState<Page>('desk')
    const mayLeaveRef = useRef<(() => Promise<boolean>) | null>(null)
    const [calibrating, calibrate] = useState(false)
    const [curveStart, chooseCurve] = useState<CurveStart>({
        side: 0,
        feel: 1,
        strength: 100,
        damping: 0,
        origin: 'desk'
    })
    const [lever, setLever] = useState(0)
    const [commDrawerOpen, setCommDrawerOpen] = useState(false)
    const [displayRawAxes, setDisplayRawAxes] =
        useState<number[]>(DEFAULT_RAW_AXES)

    const [driveHeld, setDriveHeld] = useState(false)
    const [receiving, setReceiving] = useState(false)
    const [reconnecting, setReconnecting] = useState(false)
    const heardRef = useRef(0)

    const startup = useRef<AbortController | null>(null)

    // Auto-reconnect refs
    const userDisconnectedRef = useRef(false)
    const reconnectingRef = useRef(false)
    const cancelReconnectRef = useRef(false)

    // 125 Hz → 20 fps throttle: refs accumulate, interval flushes to state
    const controllerRef = useRef<ControllerState>(defaultState)
    const rawAxesRef = useRef<number[]>(DEFAULT_RAW_AXES)
    const simulatorRef = useRef<SimulatorState>(DEFAULT_SIMULATOR_STATE)

    const resetControllerRefs = () => {
        controllerRef.current = defaultState
        rawAxesRef.current = DEFAULT_RAW_AXES
    }

    // ── Display tick (20 fps) ────────────────────────────────────────

    useEffect(() => {
        const interval = setInterval(() => {
            setDisplayState(controllerRef.current)
            setDisplayRawAxes(rawAxesRef.current)
            setSimulatorState(simulatorRef.current)
            setReceiving(Date.now() - heardRef.current < SILENCE_MS)
        }, 50)
        return () => clearInterval(interval)
    }, [])

    // ── Tauri event subscriptions ────────────────────────────────────

    useEffect(() => {
        const unlistens: UnlistenFn[] = []
        let cancelled = false

        const subscribe = async () => {
            const u1 = await listen<ControllerStatePayload>(
                'controller-state-updated',
                (e) => {
                    heardRef.current = Date.now()
                    controllerRef.current = e.payload.state
                    rawAxesRef.current = e.payload.rawAxes
                    setDriveHeld(e.payload.driveHeld)
                }
            )

            const u2 = await listen<SerialConnectionPayload>(
                'serial-connection',
                async (e) => {
                    setSerialConnected(e.payload.connected)
                    setSerialPort(e.payload.connected ? e.payload.port : null)

                    if (!e.payload.connected) {
                        resetControllerRefs()
                        heardRef.current = 0
                        await handleUnexpectedDisconnect(e.payload.port)
                    }
                }
            )

            const u3 = await listen<MqttConnectionPayload>(
                'mqtt-connection',
                (e) => setMqttConnected(e.payload.connected)
            )

            const u4 = await listen<SimulatorStatePayload>(
                'simulator-state-updated',
                (e) => {
                    simulatorRef.current = e.payload.state
                }
            )

            if (cancelled) {
                u1()
                u2()
                u3()
                u4()
            } else {
                unlistens.push(u1, u2, u3, u4)
            }
        }

        /** Retry a lost port three times, and Wi-Fi until it is back: a router restart takes minutes. */
        async function handleUnexpectedDisconnect(port: string | null) {
            if (!port || userDisconnectedRef.current || reconnectingRef.current)
                return

            startup.current?.abort()
            reconnectingRef.current = true
            setReconnecting(true)
            cancelReconnectRef.current = false
            toast.warning(
                t('Controller connection lost. Power is off. Reconnecting...')
            )

            let success = false
            for (let i = 0; i < 3 || port === WIFI_PORT; i++) {
                if (cancelReconnectRef.current) break
                await new Promise((r) => setTimeout(r, 2000))
                if (cancelReconnectRef.current) break
                try {
                    await api.serialConnect(port, 115200)
                    toast.success(t('Reconnected'))
                    success = true
                    break
                } catch (error) {
                    // Another password: trying again does not help.
                    if (String(error).includes('DATA cable')) {
                        toast.error(tMessage(String(error)))
                        cancelReconnectRef.current = true
                    }
                }
            }

            if (!success && !cancelReconnectRef.current) {
                toast.error(t('Reconnection failed. Connect manually.'))
            }
            reconnectingRef.current = false
            setReconnecting(false)
        }

        subscribe()
        return () => {
            cancelled = true
            cancelReconnectRef.current = true
            unlistens.forEach((u) => u())
        }
    }, [])

    // ── Initial data load ────────────────────────────────────────────

    useEffect(() => {
        let disposed = false
        const attempt = new AbortController()
        startup.current = attempt
        const { signal } = attempt
        const init = async () => {
            try {
                const [profs, active, mode, status, mqtt] = await Promise.all([
                    api.listProfiles(),
                    api.getActiveProfile(),
                    api.getBridgeMode(),
                    api.serialStatus(),
                    api.mqttStatus()
                ])
                if (disposed) return
                setProfiles(profs)
                setBridgeModeState(mode as BridgeMode)
                if (!signal.aborted) {
                    setSerialConnected(status.connected)
                    setSerialPort(status.port)
                }
                setMqttConnected(mqtt)

                if (active) {
                    setActiveProfileState(active)
                } else {
                    await restoreLastProfile(profs).catch((error) =>
                        toast.error(tMessage(String(error)))
                    )
                }

                if (!status.connected) {
                    await tryAutoConnect()
                }
            } catch {
                // Backend not ready yet — will retry on user action
            }
        }

        async function restoreLastProfile(profs: ProfileSummary[]) {
            const lastName = await api.getLastProfile()
            if (disposed) return
            const name =
                lastName && profs.some((p) => p.name === lastName)
                    ? lastName
                    : profs.length === 1
                      ? profs[0].name
                      : null
            if (name) {
                const profile = await api.setActiveProfile(name)
                setActiveProfileState(profile)
            }
        }

        async function tryAutoConnect() {
            const lastSerial = await api.getLastSerial()
            if (!lastSerial?.autoConnect || signal.aborted) return
            try {
                await autoConnect(api, lastSerial, signal, (ms) =>
                    waitForEvent('controller-state-updated', ms)
                )
            } catch (error) {
                if (!signal.aborted) toast.error(tMessage(String(error)))
            }
        }

        init()
        return () => {
            disposed = true
            attempt.abort()
        }
    }, [])

    // ── Actions ──────────────────────────────────────────────────────

    const setActiveProfile = useCallback(async (name: string) => {
        const profile = await api.setActiveProfile(name)
        setActiveProfileState(profile)
    }, [])

    const reloadActive = useCallback(async () => {
        setActiveProfileState(await api.getActiveProfile())
    }, [])

    const refreshProfiles = useCallback(async () => {
        setProfiles(await api.listProfiles())
    }, [])

    const setBridgeMode = useCallback(async (mode: BridgeMode) => {
        await api.setBridgeMode(mode)
        setBridgeModeState(mode)
    }, [])

    const changeLanguage = useCallback(
        async (language: Language) => {
            await api.setLanguage(language)
            saveLanguage(language)
            applyLanguage(language)
            setActiveProfileState(await api.getActiveProfile())
            await refreshProfiles()
        },
        [refreshProfiles]
    )

    const serialConnect = useCallback(async (port: string, baud: number) => {
        startup.current?.abort()
        userDisconnectedRef.current = false
        cancelReconnectRef.current = true
        await api.serialConnect(port, baud)
    }, [])

    const serialDisconnect = useCallback(async () => {
        startup.current?.abort()
        userDisconnectedRef.current = true
        cancelReconnectRef.current = true
        await api.serialDisconnect()
    }, [])

    const guardPage = useCallback<BridgeState['guardPage']>((mayLeave) => {
        mayLeaveRef.current = mayLeave
    }, [])

    const mayLeavePage = useCallback(
        async () => !mayLeaveRef.current || mayLeaveRef.current(),
        []
    )

    const [editorProfile, selectEditor] = useState<string | null>()
    const openEditor = useCallback(
        async (name?: string) => {
            if (await mayLeavePage()) {
                selectEditor(name ?? null)
                showPage('editor')
            }
        },
        [mayLeavePage]
    )
    const setPage = useCallback(
        async (next: Page) => {
            if (await mayLeavePage()) {
                selectEditor(undefined)
                showPage(next)
            }
        },
        [mayLeavePage]
    )

    const openLever = useCallback(
        (index: number, calibration = false) => {
            calibrate(calibration)
            setLever(index)
            setPage('levers')
        },
        [setPage]
    )

    // ── Render ───────────────────────────────────────────────────────

    const value: BridgeState = {
        activeProfile,
        profiles,
        controllerState: displayState,
        rawAxes: displayRawAxes,
        driveHeld,
        receiving,
        reconnecting,
        serialConnected,
        serialPort,
        mqttConnected,
        simulatorState,
        bridgeMode,
        page,
        lever,
        calibrating,
        commDrawerOpen,
        setActiveProfile,
        reloadActive,
        refreshProfiles,
        setBridgeMode,
        changeLanguage,
        serialConnect,
        serialDisconnect,
        setPage,
        guardPage,
        mayLeavePage,
        editorProfile,
        openEditor,
        openLever,
        curveStart,
        openCurve(start) {
            chooseCurve(start)
            void setPage('haptics')
        },
        setCommDrawerOpen
    }

    return (
        <BridgeContext.Provider value={value}>
            {children}
        </BridgeContext.Provider>
    )
}
