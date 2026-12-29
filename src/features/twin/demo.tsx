import {
    createContext,
    useContext,
    useState,
    useEffect,
    type ReactNode
} from 'react'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { useT } from '@/lib/i18n'
import { atRest, sample, press } from '@/lib/demo'
import { rings, type Dashboard } from '@/lib/twin'
import { DESK_BUTTONS } from '@/assets/desk'
import { LeverPicture } from '@/features/levers/components/lever-picture'
import { control } from './stage'

function useSession() {
    const { page, serialConnected, mqttConnected, setPage } = useBridgeStore()
    const { dirty } = useProfileDraft()
    const available = !dirty && !serialConnected && !mqttConnected
    const allowed =
        available &&
        page !== 'settings' &&
        page !== 'vehicles' &&
        page !== 'service' &&
        page !== 'editor'
    const [requested, request] = useState(false)
    const enabled = allowed && requested
    if (requested && !allowed) request(false)
    const [playing, play] = useState(false)
    const [state, set] = useState(atRest)
    useEffect(() => {
        if (!enabled || !playing) return
        const start = performance.now()
        const id = setInterval(
            () => set(sample((performance.now() - start) / 1000)),
            80
        )
        return () => clearInterval(id)
    }, [enabled, playing])
    useEffect(() => {
        if (playing || !state.pressed.length) return
        const timer = setTimeout(
            () => set((old) => ({ ...old, pressed: [] })),
            320
        )
        return () => clearTimeout(timer)
    }, [playing, state.pressed])
    const t = useT()
    const brake = Math.max(state.axes[1], 1 - state.axes[0] * 2)
    const gauges = [
        {
            name: t('Brake pipe'),
            part: ((1 - brake) * 5) / 6,
            value: ((1 - brake) * 5).toFixed(1) + ' bar',
            color: brake > 0.2 ? '#ff414a' : '#58d4ff'
        },
        {
            name: t('Brake cylinder'),
            part: brake,
            value: (brake * 4).toFixed(1) + ' bar',
            color: '#58d4ff'
        },
        {
            name: t('Drive lever'),
            part: state.axes[0],
            value: Math.round(state.axes[0] * 100) + '%',
            color: '#58d4ff'
        }
    ]
    const lamps = [6, 11, 60, 61, 3, 5, 62, 63].map((id, i) => ({
        name:
            i === 0 ? 'SHP' : t(DESK_BUTTONS.find((b) => b.index === id)!.name),
        on: state.lit.includes(id),
        color:
            id === 60 || id === 6
                ? '#ff414a'
                : id === 11 || id === 61
                  ? '#ffbc36'
                  : '#58e690'
    }))
    const data: Dashboard = {
        gauges,
        lamps,
        lights: Object.fromEntries(
            state.lit.map((n) => [
                n,
                n < 3
                    ? '#ffffff'
                    : n === 6 || n === 60
                      ? '#ff414a'
                      : n === 11 || n === 61
                        ? '#ffbc36'
                        : '#58e690'
            ])
        )
    }
    function input(id: number) {
        play(false)
        set((old) => press(old, id))
    }
    function move(i: number, v: number) {
        play(false)
        set((old) => ({
            ...old,
            axes: old.axes.map((x, j) => (i === j ? v : x))
        }))
    }
    function lights() {
        play(false)
        set((old) => ({
            ...old,
            lit: old.lit.length === rings.length ? [] : rings
        }))
    }
    async function start() {
        if (!available || page !== 'settings') return
        await setPage('twin')
        set(atRest())
        play(true)
        request(true)
    }
    function stop() {
        play(false)
        request(false)
    }
    return {
        enabled,
        available,
        playing,
        play,
        start,
        stop,
        move,
        input,
        lights,
        state,
        data
    }
}
const Context = createContext<ReturnType<typeof useSession> | null>(null)
export function DemoProvider({ children }: { children: ReactNode }) {
    const demo = useSession()
    return <Context.Provider value={demo}>{children}</Context.Provider>
}
export function useDemo() {
    const demo = useContext(Context)
    if (!demo) throw Error('Missing demo provider')
    return demo
}
export function DemoBar() {
    const t = useT(),
        demo = useDemo()
    const { page, setPage } = useBridgeStore()
    if (!demo.enabled) return null
    return (
        <div className="flex flex-wrap items-center gap-2 border-b bg-muted/50 px-(--shell-inset) py-2">
            <span className="mr-auto text-xs font-medium">
                {t('Simulated inputs · offline')}
            </span>
            {(
                [
                    ['twin', 'Digital twin'],
                    ['levers', 'Levers'],
                    ['buttons', 'Buttons'],
                    ['screen', 'Screen']
                ] as const
            ).map(([id, label]) => (
                <button
                    type="button"
                    className={control}
                    key={id}
                    aria-current={page === id ? 'page' : undefined}
                    onClick={() => setPage(id)}
                >
                    {t(label)}
                </button>
            ))}
            <button
                type="button"
                className={control}
                onClick={() => demo.play(!demo.playing)}
            >
                {t(demo.playing ? 'Pause demo' : 'Replay demo')}
            </button>
            <button type="button" className={control} onClick={demo.stop}>
                {t('Exit demo')}
            </button>
        </div>
    )
}
export function DemoControls() {
    const demo = useDemo(),
        t = useT()
    return (
        <div className="grid gap-3 sm:grid-cols-2">
            {demo.state.axes.map((v, i) => (
                <label key={i} className="text-sm">
                    {t(i ? 'Right lever' : 'Left lever')} ·{' '}
                    {Math.round(v * 100)}%
                    <input
                        type="range"
                        min="0"
                        max="100"
                        className="block w-full accent-primary"
                        value={v * 100}
                        onChange={(e) =>
                            demo.move(i, Number(e.target.value) / 100)
                        }
                    />
                </label>
            ))}
        </div>
    )
}
export function DemoInputs() {
    const { page } = useBridgeStore(),
        demo = useDemo(),
        t = useT()
    return (
        <div className="flex h-full flex-col gap-5 overflow-auto p-6">
            <h2 className="text-xl font-semibold">
                {t(page === 'levers' ? 'Levers' : 'Buttons')} ·{' '}
                {t('Local demo')}
            </h2>
            {page === 'levers' ? (
                <>
                    <div className="grid flex-1 grid-cols-2 gap-3">
                        {demo.state.axes.map((v, i) => (
                            <div
                                className="relative min-h-56 rounded-xl bg-muted"
                                key={i}
                            >
                                <LeverPicture
                                    raw={Math.round(v * 16383)}
                                    twoEnds={!!i}
                                />
                            </div>
                        ))}
                    </div>
                    <DemoControls />
                </>
            ) : (
                <>
                    <div className="grid flex-1 grid-cols-3 gap-3">
                        {DESK_BUTTONS.map(({ index, name }) => (
                            <button
                                type="button"
                                key={index}
                                aria-pressed={demo.state.lit.includes(index)}
                                className="flex items-center gap-3 rounded-lg border bg-card px-3 py-2 text-left text-sm hover:bg-muted aria-pressed:border-primary"
                                onClick={() => demo.input(index)}
                            >
                                <span
                                    className="size-5 shrink-0 rounded-full border-[3px] bg-slate-800"
                                    style={{
                                        borderColor: demo.data.lights[index],
                                        boxShadow: demo.data.lights[index]
                                            ? '0 0 7px ' +
                                              demo.data.lights[index]
                                            : undefined
                                    }}
                                />
                                {t(name)}
                            </button>
                        ))}
                    </div>
                    <button
                        type="button"
                        className={control}
                        onClick={demo.lights}
                    >
                        {t('Toggle demo lights')}
                    </button>
                </>
            )}
        </div>
    )
}
