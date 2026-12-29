import { useRef, useState, useEffect } from 'react'
import { Play, Pause, RotateCcw } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Stage } from '@/features/twin/stage'
import { release, sampleForce, type Profile, type Knot } from '@/lib/haptics'
import { useT } from '@/lib/i18n'
import { useTheme } from '@/hooks/use-theme'

export function Simulator({
    profile,
    points,
    side,
    x,
    seek,
    valid,
    running,
    play
}: {
    profile: Profile
    points: Knot[]
    side: number
    x: number
    seek: (v: number) => void
    valid: boolean
    running: boolean
    play: (v: boolean) => void
}) {
    const t = useT(),
        theme = useTheme()
    const [speed, velocity] = useState(0)
    const angle = useRef(x)
    useEffect(() => {
        angle.current = x
    }, [x])
    useEffect(() => {
        if (!running || !valid) return
        let frame = 0,
            prev = performance.now(),
            v = 0,
            at = angle.current
        const start = prev
        function step(now: number) {
            const state = release(points, profile, at, v, (now - prev) / 1000)
            prev = now
            at = state.x
            v = state.velocity
            seek(at)
            velocity(v)
            if (
                now - start >= 4000 ||
                (now - start > 300 && Math.abs(v) < 0.0005)
            ) {
                play(false)
                return
            }
            frame = requestAnimationFrame(step)
        }
        frame = requestAnimationFrame(step)
        return () => cancelAnimationFrame(frame)
    }, [running, valid, points, profile, play, seek])
    return (
        <section className="simulation">
            <div className="flex items-center justify-between">
                <h3>{t('3D simulation')}</h3>
                <span className="text-sm tabular-nums">
                    {x.toFixed(1)}° ·{' '}
                    {(
                        (sampleForce(points, x * 100, running ? speed : 0) *
                            profile.strength) /
                        100
                    ).toFixed(2)}{' '}
                    N
                </span>
            </div>
            <div className="relative my-2 h-[clamp(150px,23vh,275px)] overflow-hidden rounded-lg bg-stage">
                <Stage
                    title={t('3D simulation')}
                    focus={side ? 'Train brake' : 'Drive lever'}
                    frame={{
                        angles: side ? [0, -x] : [-x, 0],
                        pressed: [],
                        push: 0,
                        turns: [0, 0],
                        dashboard: { lights: {}, lamps: [], gauges: [] },
                        dark:
                            theme === 'dark' ||
                            (theme === 'system' &&
                                matchMedia('(prefers-color-scheme: dark)')
                                    .matches)
                    }}
                />
            </div>
            <input
                aria-label={t('Simulation angle')}
                type="range"
                min={-44.3}
                max={44.3}
                step={0.1}
                value={x}
                onChange={(e) => {
                    play(false)
                    seek(+e.target.value)
                }}
            />
            <div className="mt-2 flex gap-2">
                <Button
                    size="sm"
                    className="flex-1"
                    variant="outline"
                    disabled={!valid}
                    onClick={() => play(!running)}
                >
                    {running ? <Pause /> : <Play />}
                    {t(running ? 'Pause' : 'Release lever')}
                </Button>
                <Button
                    size="sm"
                    variant="ghost"
                    title={t('Reset view')}
                    aria-label={t('Reset view')}
                    onClick={() => {
                        play(false)
                        seek(0)
                    }}
                >
                    <RotateCcw />
                </Button>
            </div>
        </section>
    )
}
