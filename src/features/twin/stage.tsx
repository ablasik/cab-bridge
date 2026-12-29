import { useRef, memo, lazy, Suspense, useLayoutEffect, useState } from 'react'
import { ErrorBoundary } from 'react-error-boundary'
import { PICTURES } from '@/assets/desk'
import { useLanguage, useT } from '@/lib/i18n'
import type { Frame, View } from './scene'
import type { Dashboard } from '@/lib/twin'

export function paint(
    canvas: HTMLCanvasElement,
    d: Dashboard,
    pl: boolean,
    title: string
) {
    const c = canvas.getContext('2d')!
    c.fillStyle = '#030608'
    c.fillRect(0, 0, 480, 320)
    c.fillStyle = '#24446d'
    c.fillRect(0, 0, 480, 27)
    c.fillStyle = 'white'
    c.font = 'bold 19px monospace'
    c.textAlign = 'left'
    c.fillText(title, 9, 20, 440)
    if (d.vehicle) {
        const { selected, rows, mode } = d.vehicle
        const current = rows[selected]
        const box = (
            x: number,
            y: number,
            w: number,
            h: number,
            r: number,
            color: string
        ) => {
            c.fillStyle = color
            c.beginPath()
            c.roundRect(x, y, w, h, r)
            c.fill()
        }
        const label = (
            text: string,
            x: number,
            y: number,
            max: number,
            size: number,
            color = '#f1f6fc',
            align: CanvasTextAlign = 'left'
        ) => {
            c.font = '500 ' + size + 'px system-ui'
            c.textAlign = align
            c.fillStyle = color
            c.textBaseline = 'middle'
            c.fillText(text, x, y, max)
        }
        box(0, 0, 480, 320, 0, '#0b1421')
        box(0, 0, 480, 57, 0, '#142436')
        label(title, 20, 28, 315, 26)
        for (let i = 0; i < 5; i++)
            box(355 + i * 22, 26, 16, 5, 2, i === 0 ? '#5de4e5' : '#526578')
        if (mode && current) {
            label(
                mode === 2
                    ? pl
                        ? 'Potwierdź polecenie'
                        : 'Confirm command'
                    : pl
                      ? 'Wybierz wartość'
                      : 'Choose value',
                22,
                91,
                430,
                19,
                '#ffc56b'
            )
            label(current[0], 22, 132, 425, 30)
            if (mode === 1) {
                box(18, 167, 444, 92, 14, '#12435b')
                label(
                    current[1] === '?' ? '…' : current[1],
                    240,
                    213,
                    420,
                    45,
                    '#f1f6fc',
                    'center'
                )
            } else {
                label(
                    pl
                        ? 'Wysłać polecenie do SimRail?'
                        : 'Send command to SimRail?',
                    20,
                    198,
                    440,
                    24
                )
                label(
                    pl
                        ? 'Przytrzymaj MENU, aby anulować'
                        : 'Hold MENU to cancel',
                    20,
                    238,
                    440,
                    18,
                    '#b1c6d9'
                )
            }
        } else {
            rows.forEach(([name, value], i) => {
                const y = 86 + i * 43
                if (i === selected) {
                    box(9, y - 20, 456, 40, 9, '#12435b')
                    box(10, y - 11, 4, 22, 2, '#5de4e5')
                } else if (i && i - 1 !== selected)
                    box(60, y - 22, 400, 1, 0, '#26394c')
                label(i === selected ? '›' : '·', 30, y - 1, 24, 28, '#5de4e5')
                label(name, 61, y, 248, 21)
                label(
                    value === '?' ? '—' : value || (pl ? 'Impuls' : 'Pulse'),
                    431,
                    y,
                    118,
                    18,
                    value === '?' ? '#b1c6d9' : '#5de4e5',
                    'right'
                )
            })
            if (!rows.length)
                label(
                    pl
                        ? 'Brak funkcji do wyświetlenia'
                        : 'No functions to display',
                    22,
                    107,
                    425,
                    24,
                    '#b1c6d9'
                )
        }
        box(0, 280, 480, 40, 0, '#142436')
        label(
            pl ? 'MENU · funkcje pojazdu' : 'MENU · vehicle controls',
            18,
            301,
            446,
            16,
            '#b1c6d9'
        )
        c.textBaseline = 'alphabetic'
        return
    }
    d.gauges.forEach((g, i) => {
        const y = 68 + 50 * i
        c.fillStyle = '#fff'
        c.font = '20px monospace'
        c.textAlign = 'left'
        c.fillText(g.name, 10, y, 222)
        c.textAlign = 'right'
        c.font = 'bold 32px monospace'
        c.fillText(pl ? g.value.replace('.', ',') : g.value, 470, y, 224)
        c.fillStyle = '#242e3a'
        c.fillRect(10, y + 8, 460, 5)
        c.fillStyle = g.color
        c.fillRect(10, y + 8, 460 * g.part, 5)
    })
    c.textAlign = 'center'
    d.lamps.forEach((l, i) => {
        const x = 3 + (i % 2) * 239,
            row = Math.floor(i / 2),
            y = 188 + (row ? 14 + row * 28 : 0)
        c.fillStyle = l.on ? l.color : '#242b38'
        c.fillRect(x, y, 235, row ? 26 : 38)
        c.fillStyle = l.on ? '#05080b' : '#95a2b3'
        c.font = row ? 'bold 18px monospace' : 'bold 23px monospace'
        c.fillText(l.name, x + 117, y + (row ? 20 : 27), 218)
    })
}
export const control =
    'rounded-md border bg-card px-2.5 py-1.5 text-xs font-medium hover:bg-muted disabled:opacity-45 disabled:cursor-not-allowed'
const Scene = lazy(() => import('./scene'))
function StageView({
    frame,
    title,
    focus
}: {
    frame: Frame
    title: string
    focus: View
}) {
    const [screen] = useState(() =>
        Object.assign(document.createElement('canvas'), {
            width: 480,
            height: 320
        })
    )
    const [shot, choose] = useState({ view: focus, focus })
    const [rotated, rotate] = useState(false)
    if (shot.focus !== focus) {
        choose({ view: focus, focus })
        rotate(false)
    }
    const t = useT(),
        lang = useLanguage()
    const { vehicle, gauges, lamps } = frame.dashboard
    const screenKey = JSON.stringify([lang, title, vehicle ?? [gauges, lamps]])
    const painted = useRef<string>(null)
    useLayoutEffect(() => {
        if (painted.current === screenKey) return
        paint(screen, frame.dashboard, lang === 'pl', title)
        painted.current = screenKey
    }, [screen, screenKey, frame.dashboard, lang, title])
    const fallback = (
        <>
            <img
                src={PICTURES.hero}
                alt=""
                className="absolute inset-0 size-full object-contain"
            />
            <p className="absolute bottom-3 left-4 text-xs">
                {t('3D unavailable · static preview')}
            </p>
        </>
    )
    return (
        <div className="cad-stage absolute inset-0 overflow-hidden">
            <ErrorBoundary fallback={fallback}>
                <Suspense
                    fallback={
                        <p className="absolute inset-0 grid place-items-center text-sm">
                            {t('Loading model…')}
                        </p>
                    }
                >
                    <div
                        className="absolute inset-0 cursor-grab active:cursor-grabbing"
                        onDoubleClick={() => {
                            choose({ view: focus, focus })
                            rotate(false)
                        }}
                    >
                        <Scene
                            label={t('Digital twin')}
                            frame={{
                                ...frame,
                                showLabels:
                                    !rotated &&
                                    shot.view === 'Perspective' &&
                                    focus === 'Perspective' &&
                                    !!frame.labels,
                                onOrbit: () => rotate(true)
                            }}
                            shot={shot}
                            screen={screen}
                            screenKey={screenKey}
                        />
                    </div>
                    <div className="camera-actions absolute top-3 right-[var(--inset,1rem)] z-10 flex max-w-[calc(100%-2rem)] flex-wrap justify-end gap-2">
                        <select
                            aria-label={t('Camera')}
                            className={control}
                            value={shot.view}
                            onChange={(event) => {
                                choose({
                                    view: event.target.value as View,
                                    focus
                                })
                                rotate(false)
                            }}
                        >
                            {[
                                ...new Set<View>([
                                    focus,
                                    'Perspective',
                                    'Front view',
                                    'Overhead',
                                    'LCD'
                                ])
                            ].map((view) => (
                                <option key={view} value={view}>
                                    {view === 'LCD' ? view : t(view)}
                                </option>
                            ))}
                        </select>
                        {rotated && (
                            <button
                                type="button"
                                className={control}
                                onClick={() => {
                                    choose({ view: focus, focus })
                                    rotate(false)
                                }}
                            >
                                {t('Reset view')}
                            </button>
                        )}
                    </div>
                    {frame.demoInput && (
                        <p className="absolute bottom-1 left-0 right-0 text-center text-xs text-white">
                            {t(
                                'Click a button or turn a knob · Drag to rotate'
                            )}
                        </p>
                    )}
                </Suspense>
            </ErrorBoundary>
        </div>
    )
}

// Input closures use the latest selection without forcing a WebGL redraw on every serial frame.
export const Stage = memo(
    StageView,
    (a, b) =>
        a.title === b.title &&
        a.focus === b.focus &&
        a.frame.demoInput === b.frame.demoInput &&
        a.frame.pick === b.frame.pick &&
        JSON.stringify(a.frame) === JSON.stringify(b.frame)
)
