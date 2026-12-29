import { useEffect, useRef, useState } from 'react'
import { Activity, Cable, Cpu, FileText, Joystick, Power } from 'lucide-react'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useT } from '@/lib/i18n'
import { Jump } from '@/features/desk/components/desk-page'
import { ControllerRow } from '@/features/settings/components/controller-row'
import { useTwin } from './twin-page'
import { Service } from './tools'
import type { ControllerLive } from '@/lib/controller'

function History({ live }: { live: ControllerLive }) {
    const t = useT(),
        last = useRef(live)
    const [history, record] = useState<ControllerLive[]>([live])
    useEffect(() => {
        last.current = live
    }, [live])
    useEffect(() => {
        const id = setInterval(
            () => record((old) => [...old.slice(-59), last.current]),
            1000
        )
        return () => clearInterval(id)
    }, [])
    const samples = history.map((s) =>
        s.portMv === undefined ? undefined : s.portMv / 1000
    )
    const temp = history.map((s) =>
        s.levers.reduce<number | undefined>(
            (v, l) =>
                l.temperature === undefined
                    ? v
                    : Math.max(v ?? -Infinity, l.temperature),
            undefined
        )
    )
    const warnings = [
        ...new Set(
            history.flatMap((s) =>
                s.levers.flatMap((l, i) =>
                    l.fault
                        ? [
                              t('Lever {n}', { n: i + 1 }) +
                                  ' · ' +
                                  t('Drive fault') +
                                  ' ' +
                                  l.fault
                          ]
                        : []
                )
            )
        )
    ]
    return (
        <section className="mt-6 px-4">
            <h2>{t('Last minute')}</h2>
            {[samples, temp].map((values, i) => {
                const known = values.filter((x) => x != null)
                if (!known.length) return null
                const low = Math.floor(Math.min(...known)) - 1,
                    high = Math.ceil(Math.max(...known)) + 1
                const label = i ? t('Peak motor temperature') : 'USB-C'
                return (
                    <div key={i} className="mt-4">
                        <div className="flex items-center justify-between">
                            <b>{label}</b>
                            <span className="tabular-nums text-sm">
                                {Math.min(...known).toFixed(2)} –{' '}
                                {Math.max(...known).toFixed(2)} {i ? '°C' : 'V'}
                            </span>
                        </div>
                        <svg
                            role="img"
                            aria-label={label}
                            viewBox="0 0 600 60"
                            preserveAspectRatio="none"
                            className="mt-2 h-14 w-full rounded-md bg-muted text-primary"
                        >
                            <path
                                stroke="currentColor"
                                strokeWidth="2"
                                fill="none"
                                d={values
                                    .map((v, j) =>
                                        v === undefined
                                            ? ''
                                            : (j && values[j - 1] !== undefined
                                                  ? 'L'
                                                  : 'M') +
                                              (600 - (values.length - j) * 10) +
                                              ' ' +
                                              (55 -
                                                  (50 * (v - low)) /
                                                      (high - low)) +
                                              'h2'
                                    )
                                    .join(' ')}
                            />
                        </svg>
                    </div>
                )
            })}
            {warnings.map((w) => (
                <p key={w} className="text-sm text-destructive">
                    {w}
                </p>
            ))}
        </section>
    )
}

export function ServicePage() {
    const t = useT(),
        { setPage, serialConnected, setCommDrawerOpen, openLever } =
            useBridgeStore()
    const { tools, live, indices } = useTwin()
    return (
        <div className="workspace service-workspace">
            <section className="work-list">
                <h1>{t('Service')}</h1>
                <p className="px-4 text-muted-foreground">
                    {t('Connect the desk and close the game before testing.')}
                </p>
                <div className="mt-5 border-t">
                    <Jump
                        icon={Cable}
                        label={t('Connection')}
                        detail={t(
                            serialConnected
                                ? 'Desk connected'
                                : 'Desk not connected'
                        )}
                        onClick={() => setPage('settings')}
                    />
                    <div className="service-module">
                        <Cpu
                            size={19}
                            className="shrink-0 text-muted-foreground"
                        />
                        <ControllerRow />
                    </div>
                    <Jump
                        icon={Power}
                        label={t('Power supply')}
                        detail={
                            live
                                ? t(
                                      live.weakFive || live.lampShort
                                          ? 'Fault detected'
                                          : live.lampSupply
                                            ? 'Ready'
                                            : 'No power'
                                  )
                                : t('No desk frames')
                        }
                        onClick={() => setPage('settings')}
                    />
                    {indices.map(
                        (id, i) =>
                            id >= 0 && (
                                <Jump
                                    key={i}
                                    icon={Joystick}
                                    label={t(i ? 'Right lever' : 'Left lever')}
                                    detail={t('Calibration')}
                                    onClick={() => openLever(id, true)}
                                />
                            )
                    )}
                    <Jump
                        icon={Activity}
                        label={t('Telemetry')}
                        onClick={() => setPage('twin')}
                    />
                    <Jump
                        icon={FileText}
                        label={t('Log')}
                        onClick={() => setCommDrawerOpen(true)}
                    />
                </div>
                {live && <History live={live} />}
            </section>
            <aside className="inspector flex flex-col gap-4 text-sm">
                <h2>{t('Tests and diagnostics')}</h2>
                <Service
                    key={String(serialConnected) + '-' + tools.config?.revision}
                    {...tools}
                />
            </aside>
        </div>
    )
}
