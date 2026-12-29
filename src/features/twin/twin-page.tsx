import { DemoControls, useDemo } from './demo'
import { useEffect, useRef, useState } from 'react'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useController } from '@/hooks/use-controller'
import { useIsDesk } from '@/hooks/use-desk'
import { useLanguage, useT } from '@/lib/i18n'
import {
    angle,
    bit,
    dashboard,
    position,
    rings,
    slots,
    type Dashboard
} from '@/lib/twin'
import { control, paint } from './stage'
import { Haptics, Service } from './tools'

export function Monitor({ data, title }: { data: Dashboard; title: string }) {
    const ref = useRef<HTMLCanvasElement>(null)
    const lang = useLanguage()
    useEffect(
        () => paint(ref.current!, data, lang === 'pl', title),
        [data, title, lang]
    )
    return (
        <canvas
            aria-label={title}
            className="w-full rounded-lg border"
            width={480}
            height={320}
            ref={ref}
        />
    )
}

export function useTwin() {
    const {
        serialConnected,
        receiving,
        mqttConnected,
        activeProfile,
        simulatorState,
        rawAxes,
        controllerState
    } = useBridgeStore()
    const modular = useIsDesk()
    const connected = serialConnected && modular && receiving
    const controller = useController(serialConnected, true)
    const { config, state } = controller
    const live =
        connected && state?.revision === config?.revision ? state : null
    const t = useT()

    const session = useDemo()
    const demo = session.enabled
    const { axes: demoAxes, turns } = session.state
    const indices = slots(config)
    const positions = demo
        ? demoAxes
        : indices.map((i) =>
              connected ? position(i, rawAxes, config, live) : null
          )
    const angles = positions.map((v, i) =>
        angle(v, config?.levers[indices[i]]?.brake ?? !!i)
    )
    const pressed = connected
        ? rings.filter((n) => bit(controllerState.buttons, n))
        : []
    const sim =
        mqttConnected && simulatorState.timestamp > 0 ? simulatorState : null
    const data = demo
        ? session.data
        : dashboard(activeProfile, sim, live?.lights)
    const title = demo
        ? t('Local demo')
        : sim
          ? t('Driving')
          : t('Waiting for telemetry')
    const tools = {
        config,
        live,
        indices,
        positions,
        pressed,
        angles,
        reload: controller.reload
    }

    return {
        tools,
        controller,
        connected,
        title,
        data,
        live,
        positions,
        pressed: demo ? session.state.pressed : pressed,
        angles,
        indices,
        turns: demo ? turns : [live?.lightTurn ?? 0, live?.menuTurn ?? 0]
    }
}
export type Twin = ReturnType<typeof useTwin>
export function TwinInspector({ twin }: { twin: Twin }) {
    const { activeProfile } = useBridgeStore()
    const { tools, title, data, pressed, live, connected, positions, angles } =
        twin
    const t = useT(),
        session = useDemo(),
        demo = session.enabled
    const [tab, setTab] = useState('Telemetry')
    return (
        <>
            <div className="grid grid-cols-2 gap-3 mb-4">
                {positions.map((v, i) => (
                    <div key={i} className="grid gap-1 text-xs">
                        <span className="text-muted-foreground">
                            {t(i ? 'Right lever' : 'Left lever')}
                        </span>
                        <strong className="text-sm tabular-nums">
                            {v === null
                                ? '—'
                                : (-angles[i]).toFixed(1) +
                                  '° · ' +
                                  Math.round(v * 100) +
                                  '%'}
                        </strong>
                        <progress
                            className="w-full h-1.5 accent-primary"
                            max={1}
                            value={v ?? 0}
                        />
                    </div>
                ))}
            </div>
            <div className="flex gap-0.5 border-b pb-2">
                {(['Telemetry', 'Haptics', 'Service'] as const).map((key) => (
                    <button
                        type="button"
                        key={key}
                        aria-pressed={tab === key}
                        className="flex-1 rounded-md py-2 text-xs font-medium text-muted-foreground hover:bg-muted aria-pressed:bg-muted aria-pressed:text-foreground"
                        onClick={() => setTab(key)}
                    >
                        {t(key)}
                    </button>
                ))}
            </div>
            <div className="flex flex-col gap-4 py-4 text-sm">
                {tab === 'Telemetry' ? (
                    <>
                        <Monitor data={data} title={title} />
                        <div className="flex justify-between">
                            <strong>{t('Button lights')}</strong>
                            <span>
                                {Object.keys(data.lights).length} /{' '}
                                {rings.length}
                            </span>
                        </div>
                        <div className="grid grid-cols-6 gap-2">
                            {rings.map((n) => (
                                <div
                                    key={n}
                                    className="flex flex-col items-center gap-1 text-xs tabular-nums"
                                >
                                    <span
                                        className={
                                            'size-6 rounded-full border-[3px] ' +
                                            (pressed.includes(n)
                                                ? 'bg-primary'
                                                : 'bg-muted')
                                        }
                                        style={
                                            data.lights[n]
                                                ? {
                                                      borderColor:
                                                          data.lights[n],
                                                      boxShadow:
                                                          '0 0 7px ' +
                                                          data.lights[n]
                                                  }
                                                : {}
                                        }
                                    />
                                    {n}
                                </div>
                            ))}
                        </div>
                        {demo ? (
                            <button
                                type="button"
                                className={control}
                                onClick={session.lights}
                            >
                                {t('Toggle demo lights')}
                            </button>
                        ) : (
                            <p className="text-xs text-muted-foreground">
                                {t(
                                    live?.lights !== undefined
                                        ? 'Lamp commands from the desk'
                                        : 'Lamp mapping from profile'
                                )}
                            </p>
                        )}
                    </>
                ) : tab === 'Haptics' ? (
                    <Haptics {...tools} />
                ) : (
                    <Service
                        key={
                            String(connected) +
                            '-' +
                            tools.config?.revision +
                            '-' +
                            activeProfile?.name
                        }
                        {...tools}
                    />
                )}
            </div>
        </>
    )
}
export function DemoScreen() {
    const t = useT(),
        demo = useDemo()
    return (
        <div className="flex h-full flex-col gap-5 overflow-auto p-5">
            <h2 className="text-xl font-semibold">
                {t('Screen')} · {t('Local demo')}
            </h2>
            <div className="grid min-h-52 flex-1 place-items-center [container-type:size]">
                <div className="w-[min(100cqw,150cqh,48rem)]">
                    <Monitor data={demo.data} title={t('Driving')} />
                </div>
            </div>
            <DemoControls />
        </div>
    )
}
