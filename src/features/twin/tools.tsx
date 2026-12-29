import { Button } from '@/components/ui/button'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { isCalibrated, needsManualNeutral } from '@/lib/lever'
import { useState } from 'react'
import header from '../../../src-firmware/firmware/feels.h?raw'
import {
    controllerApi,
    LEVER_STATUS,
    type ControllerConfig,
    type ControllerLive
} from '@/lib/controller'
import { useLanguage, useT } from '@/lib/i18n'
import { curves, rings } from '@/lib/twin'
import { control } from './stage'

const profiles = curves(header)
type ToolsProps = {
    reload: () => Promise<void>
    config: ControllerConfig | null
    live: ControllerLive | null
    indices: number[]
    angles: number[]
    positions: (number | null)[]
    pressed: number[]
}
export function Haptics(props: ToolsProps) {
    const t = useT()
    const [side, select] = useState(0)
    const { openLever } = useBridgeStore()
    return (
        <>
            <div className="flex gap-2">
                {(['Left lever', 'Right lever'] as const).map((label, i) => (
                    <button
                        type="button"
                        className={
                            control + ' flex-1 aria-pressed:border-primary'
                        }
                        key={label}
                        aria-pressed={i === side}
                        onClick={() => select(i)}
                    >
                        {t(label)}
                    </button>
                ))}
            </div>
            <Tuning
                key={[
                    side,
                    props.indices[side],
                    props.config?.levers[props.indices[side]]?.source
                ].join('-')}
                onCalibrate={() => openLever(props.indices[side], true)}
                side={side}
                {...props}
            />
        </>
    )
}
export function Tuning({
    reload,
    onCalibrate,
    side,
    config,
    live,
    indices,
    angles
}: ToolsProps & { side: number; onCalibrate: () => void }) {
    const t = useT(),
        lang = useLanguage(),
        index = indices[side],
        lever = config?.levers[index],
        sensor = live?.levers[index]
    const { openCurve, page } = useBridgeStore()
    const [draft, edit] = useState<{
        feel: number
        strength: number
        damping: number
        revision?: number
    }>()
    const { feel, strength, damping } = draft ?? {
        feel: lever?.feel ?? (side ? 10 : 1),
        strength: lever?.strength ?? 100,
        damping: lever?.damping ?? 0
    }
    const [busy, setBusy] = useState(false),
        [error, setError] = useState(false)
    const brake = lever?.brake ?? !!side
    const curve = profiles.find((p) => p.id === feel)
    const revision = config?.revision
    const pending = {
        feel,
        strength,
        damping,
        revision: draft ? draft.revision : revision
    }
    const conflict = draft !== undefined && draft.revision !== revision
    const needsNeutral = lever && needsManualNeutral(lever)
    const ready =
        !!live &&
        revision !== undefined &&
        revision === live.revision &&
        lever?.strength !== undefined &&
        live.playing === false &&
        !live.sweeping &&
        (!feel ||
            (sensor &&
                (sensor.status === LEVER_STATUS.ok ||
                    (sensor.status === LEVER_STATUS.notCalibrated &&
                        needsNeutral &&
                        isCalibrated(lever))) &&
                sensor.motor === 3 &&
                !sensor.fault &&
                live.lampSupply &&
                live.powerBoard &&
                !live.lampShort &&
                !live.weakFive &&
                brake === curve?.brake))
    const dirty =
        !!draft &&
        (feel !== lever?.feel ||
            strength !== lever?.strength ||
            damping !== lever?.damping)
    async function apply() {
        if (!ready || busy || !dirty || conflict) return
        setBusy(true)
        setError(false)
        try {
            await controllerApi.haptics(
                index,
                feel,
                strength,
                damping,
                revision
            )
            await reload()
            edit(undefined)
        } catch {
            setError(true)
        } finally {
            setBusy(false)
        }
    }
    return (
        <>
            <Button
                variant="outline"
                type="button"
                onClick={() =>
                    openCurve({
                        side,
                        feel: feel || (brake ? 10 : 1),
                        strength,
                        damping,
                        origin: page
                    })
                }
            >
                {t('Edit force curve')}
            </Button>
            {!!((live?.customMask ?? 0) & (1 << index)) && (
                <p role="status" className="font-medium text-warning">
                    {t(
                        'Custom curve active. Saving a preset restores factory tuning.'
                    )}
                </p>
            )}
            <label className="grid gap-1">
                {t('Force profile')}
                <select
                    className={control}
                    disabled={busy}
                    value={feel}
                    onChange={(e) =>
                        edit({ ...pending, feel: Number(e.target.value) })
                    }
                >
                    <option value={0}>{t('No motor force')}</option>
                    {profiles
                        .filter((p) => p.brake === brake || p.id === feel)
                        .map((p) => (
                            <option key={p.id} value={p.id}>
                                {p[lang]}
                            </option>
                        ))}
                </select>
            </label>
            <div className="rounded-lg border bg-muted/40 p-2 text-xs">
                <div className="flex justify-between">
                    <span>{t('Grip force')} · N</span>
                    <span>{(-angles[side]).toFixed(1)}°</span>
                </div>
                <svg
                    viewBox="0 0 300 128"
                    className="w-full text-primary"
                    role="img"
                    aria-label={t('Force profile')}
                >
                    <path
                        d="M0 64H300 M150 4V124"
                        stroke="currentColor"
                        opacity=".3"
                    />
                    <polyline
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="2"
                        points={curve?.points
                            .map(({ x, y }) =>
                                [
                                    150 + x * 3.35,
                                    64 - y * strength * 0.072
                                ].join(',')
                            )
                            .join(' ')}
                    />
                    <path
                        d={'M' + (150 - angles[side] * 3.35) + ' 0v128'}
                        stroke="#e69236"
                        strokeWidth="2"
                    />
                </svg>
                <div className="flex justify-between text-muted-foreground">
                    <span>−44.3°</span>
                    <span>0°</span>
                    <span>+44.3°</span>
                </div>
            </div>
            <label>
                {t('Force scale')} · {strength}%
                <input
                    className="block w-full accent-primary"
                    type="range"
                    min="25"
                    max="100"
                    value={strength}
                    disabled={!feel || busy}
                    onChange={(e) =>
                        edit({ ...pending, strength: +e.target.value })
                    }
                />
            </label>
            <label>
                {t('Extra damping')} · {damping}%
                <input
                    className="block w-full accent-primary"
                    type="range"
                    min="0"
                    max="100"
                    value={damping}
                    disabled={!feel || busy}
                    onChange={(e) =>
                        edit({ ...pending, damping: +e.target.value })
                    }
                />
            </label>
            <p className="text-xs text-muted-foreground">
                {t(
                    'Damping changes resistance during movement. A new force profile sets its emergency zone and may require neutral calibration.'
                )}
            </p>
            {needsNeutral && (
                <div role="alert" className="grid gap-2">
                    <p>
                        {t(
                            'Neutral is missing. Calibrate this lever before driving.'
                        )}
                    </p>
                    <Button onClick={onCalibrate} variant="outline">
                        {t('Calibration')}
                    </Button>
                </div>
            )}
            {conflict && dirty && (
                <div role="alert" className="grid gap-2">
                    <p>
                        {t(
                            'Desk settings changed. Review your draft before applying it.'
                        )}
                    </p>
                    <Button
                        variant="outline"
                        onClick={() => edit({ ...pending, revision })}
                    >
                        {t('Keep my draft')}
                    </Button>
                </div>
            )}
            {draft && (
                <Button
                    variant="outline"
                    disabled={busy}
                    onClick={() => {
                        edit(undefined)
                        setError(false)
                    }}
                >
                    {t('Undo')}
                </Button>
            )}
            <button
                type="button"
                disabled={!ready || busy || !dirty || conflict}
                onClick={apply}
                className={
                    control +
                    ' bg-primary text-primary-foreground enabled:hover:bg-primary/85'
                }
            >
                {t('Apply to desk')}
            </button>
            {error ? (
                <p role="alert">
                    {t('Write rejected. Check drive and connection.')}
                </p>
            ) : !ready ? (
                <p className="text-xs">
                    {t(
                        'Preview only. Connect a ready desk with firmware 3.2 or newer and close the game.'
                    )}
                </p>
            ) : !dirty &&
              !needsNeutral &&
              !((live?.customMask ?? 0) & (1 << index)) ? (
                <p role="status">{t('In sync with desk')}</p>
            ) : null}
        </>
    )
}
type Recordings = { ranges: number[][]; buttons: number[] }
function empty(): Recordings {
    return { ranges: [[], []], buttons: [] }
}
export function Service({
    live,
    config,
    indices,
    positions,
    pressed
}: ToolsProps) {
    const t = useT()
    const [recording, setRecording] = useState(false)
    const [test, setTest] = useState(empty)
    const [message, setMessage] = useState('')
    const [busy, setBusy] = useState(false)
    const [sample, setSample] = useState(positions)
    if (recording && sample !== positions && live?.playing === false) {
        setSample(positions)
        setTest((old) => ({
            buttons: Array.from(new Set([...old.buttons, ...pressed])),
            ranges: positions.map((v, i) =>
                v === null
                    ? old.ranges[i]
                    : [
                          Math.min(...old.ranges[i], v),
                          Math.max(...old.ranges[i], v)
                      ]
            )
        }))
    }
    const canTest =
        live?.playing === false &&
        !live.sweeping &&
        live.lampSupply &&
        !live.weakFive &&
        !live.lampShort
    async function lamps(on: boolean) {
        setBusy(true)
        try {
            await controllerApi.lamps(on)
            setMessage(
                t(on ? 'Lamp test started · 2 min max' : 'Lamp test stopped')
            )
        } catch {
            setMessage(t('Write rejected. Check drive and connection.'))
        } finally {
            setBusy(false)
        }
    }
    async function report() {
        try {
            await navigator.clipboard.writeText(
                JSON.stringify(
                    {
                        date: new Date().toISOString(),
                        version: config?.version,
                        revision: config?.revision,
                        sensors: live,
                        test
                    },
                    null,
                    2
                )
            )
            setMessage(t('Report copied'))
        } catch {
            setMessage(t('Clipboard unavailable'))
        }
    }
    return (
        <>
            <div className="grid grid-cols-2 gap-2 text-xs">
                {[
                    [t('Firmware'), config?.version ?? '—'],
                    [
                        'USB-C',
                        live?.portMv === undefined
                            ? '—'
                            : (live.portMv / 1000).toFixed(2) + ' V'
                    ],
                    [
                        '5 V',
                        live?.weakFive === undefined
                            ? '—'
                            : live.weakFive
                              ? t('Fault detected')
                              : 'OK'
                    ],
                    [
                        '12 V',
                        live?.lampVolts === undefined
                            ? '—'
                            : live.lampShort
                              ? t('Fault detected')
                              : live.lampVolts
                                ? 'OK'
                                : '—'
                    ]
                ].map(([label, value]) => (
                    <div
                        key={label}
                        className="grid gap-1 rounded-md border px-3 py-2.5"
                    >
                        <p className="text-muted-foreground">{label}</p>
                        <strong>{value}</strong>
                    </div>
                ))}
            </div>
            {indices.map((id, i) => {
                const l = live?.levers[id],
                    range = test.ranges[i]
                return (
                    <div key={i} className="grid gap-1.5 border-b pb-4 text-sm">
                        <strong>{t(i ? 'Right lever' : 'Left lever')}</strong>
                        <p>
                            {t('Sensor')} {l?.raw ?? '—'} ·{' '}
                            {l?.temperature === undefined
                                ? '—'
                                : l.temperature + ' °C'}
                        </p>
                        <p>
                            {l
                                ? t(
                                      (
                                          [
                                              'Inactive',
                                              'Ready',
                                              'No sensor',
                                              'No magnet',
                                              'Calibration needed',
                                              'Searching',
                                              'No power'
                                          ] as const
                                      )[l.status] ?? 'Inactive'
                                  )
                                : '—'}
                            {l?.fault
                                ? ' · ' + t('Drive fault') + ' ' + l.fault
                                : ''}
                        </p>
                        {range.length > 0 && (
                            <p>
                                {t('Travel recorded')} ·{' '}
                                {range
                                    .map((n) => Math.round(n * 100) + '%')
                                    .join(' – ')}
                            </p>
                        )}
                    </div>
                )
            })}
            <div className="grid grid-cols-6 gap-1">
                {rings.map((n) => (
                    <span
                        key={n}
                        className={
                            'rounded p-1 text-center text-xs ' +
                            (pressed.includes(n)
                                ? 'bg-primary text-primary-foreground'
                                : test.buttons.includes(n)
                                  ? 'bg-emerald-500/30'
                                  : 'bg-muted')
                        }
                    >
                        {n}
                    </span>
                ))}
            </div>
            <p className="text-xs text-muted-foreground">
                {t(
                    'Move both levers and press the buttons. Numbers are protocol bits.'
                )}
            </p>
            <button
                type="button"
                className={control}
                disabled={!live || (!recording && live.playing !== false)}
                onClick={() => {
                    if (!recording) setTest(empty())
                    setRecording(!recording)
                }}
            >
                {t(recording ? 'Stop recording' : 'Record travel and buttons')}
            </button>
            <div className="flex gap-2">
                <button
                    type="button"
                    className={control + ' flex-1'}
                    disabled={!canTest || busy}
                    onClick={() => lamps(true)}
                >
                    {t('Test lamps')}
                </button>
                <button
                    type="button"
                    className={control}
                    disabled={live?.playing === undefined || busy}
                    onClick={() => lamps(false)}
                >
                    {t('Stop test')}
                </button>
            </div>
            <button
                type="button"
                className={control}
                disabled={!live}
                onClick={report}
            >
                {t('Copy service report')}
            </button>
            <p role="status" className="text-xs">
                {message ||
                    (!canTest
                        ? t(
                              'Connect the desk and close the game before testing.'
                          )
                        : null)}
            </p>
        </>
    )
}
