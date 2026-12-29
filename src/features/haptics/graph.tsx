import { useRef, type PointerEvent } from 'react'
import {
    end,
    forceAt,
    type Profile,
    type Direction,
    type Knot,
    type Range
} from '@/lib/haptics'
import { useT } from '@/lib/i18n'

const X = (x: number) => 390 + (x / end) * 344
const Y = (f: number) => 154 - f * 0.22
const colors = { away: 'var(--primary)', back: 'var(--success)' }
export const locked = (x: number, guard: Range) =>
    (x >= guard[0].x && x <= guard[1].x) ||
    (guard[2].length > 0 && x <= guard[2][guard[2].length - 1].x)
export const clamp = (n: number, min: number, max: number) =>
    Math.max(min, Math.min(max, n))

type Props = {
    profile: Profile
    points: Knot[]
    guard: Range
    direction: Direction
    selected: number
    select: (i: number) => void
    change: (p: Profile) => void
    cursor: number
    compare?: Knot[]
    seek: (x: number) => void
    both: boolean
}

export function movePoint(
    profile: Profile,
    i: number,
    direction: Direction,
    both: boolean,
    guard: Range,
    x: number,
    f: number
) {
    const points = profile.points.slice(),
        old = points[i]
    if (!old || locked(old.x, guard) || locked(Math.round(x), guard))
        return profile
    const min = i ? points[i - 1].x + 1 : -end,
        max = i < points.length - 1 ? points[i + 1].x - 1 : end
    const next =
        i === 0 || i === points.length - 1
            ? old.x
            : clamp(Math.round(x), min, max)
    // Constrain the edited ordinate to the intersection of both adjacent
    // slope cones and the dissipative directional band. The compiled sum is
    // checked separately, including detents, friction and spring.
    let floor = -600,
        ceiling = 600
    if (i === 0) floor = 0
    if (i === points.length - 1) ceiling = 0
    for (const key of both ? (['away', 'back'] as const) : [direction]) {
        const left = points[i - 1],
            right = points[i + 1]
        if (left) {
            floor = Math.max(
                floor,
                left[key] - Math.floor(2.4 * (next - left.x))
            )
            ceiling = Math.min(
                ceiling,
                left[key] + Math.floor(3.8 * (next - left.x))
            )
        }
        if (right) {
            floor = Math.max(
                floor,
                right[key] - Math.floor(3.8 * (right.x - next))
            )
            ceiling = Math.min(
                ceiling,
                right[key] + Math.floor(2.4 * (right.x - next))
            )
        }
    }
    if (!both) {
        floor = Math.max(
            floor,
            direction === 'away' ? old.back - 300 : old.away
        )
        ceiling = Math.min(
            ceiling,
            direction === 'away' ? old.back : old.away + 300
        )
    }
    if (floor > ceiling) return profile
    const value = clamp(Math.round(f), floor, ceiling)
    points[i] = {
        x: next,
        away: both || direction === 'away' ? value : old.away,
        back: both || direction === 'back' ? value : old.back
    }
    return { ...profile, points }
}

export function Graph({
    profile,
    points,
    guard,
    direction,
    selected,
    select,
    change,
    cursor,
    compare,
    seek,
    both
}: Props) {
    const t = useT(),
        drag = useRef<number | null>(null)
    function position(e: PointerEvent<SVGSVGElement>) {
        const svg = e.currentTarget,
            pt = svg.createSVGPoint()
        pt.x = e.clientX
        pt.y = e.clientY
        const m = pt.matrixTransform(svg.getScreenCTM()!.inverse())
        return {
            x: clamp(Math.round(((m.x - 390) / 344) * end), -end, end),
            y: Math.round((154 - m.y) / 0.22)
        }
    }
    const path = (list: Knot[], key: Direction, gain = 1) =>
        list.map((p) => X(p.x) + ',' + Y(p[key] * gain)).join(' ')
    return (
        <svg
            className="force-chart"
            viewBox="0 0 760 326"
            aria-label={t('Force profile')}
            role="group"
            onPointerDown={(e) => {
                if (e.button !== 0) return
                const id = (e.target as SVGElement).dataset.point
                const i = id === undefined ? -1 : Number(id)
                if (i >= 0) select(i)
                else seek(position(e).x / 100)
                drag.current = i
                e.currentTarget.setPointerCapture(e.pointerId)
            }}
            onPointerMove={(e) => {
                const i = drag.current
                if (i === null) return
                const at = position(e)
                if (i < 0) {
                    seek(at.x / 100)
                    return
                }
                change(
                    movePoint(profile, i, direction, both, guard, at.x, at.y)
                )
            }}
            onLostPointerCapture={() => {
                drag.current = null
            }}
            onPointerUp={() => {
                drag.current = null
            }}
        >
            <rect
                x="46"
                y="6"
                width="688"
                height="16"
                fill="var(--destructive)"
                opacity=".09"
            />
            <rect
                x="46"
                y="286"
                width="688"
                height="9"
                fill="var(--destructive)"
                opacity=".09"
            />
            <rect
                x="46"
                y="22"
                width="688"
                height="264"
                fill="var(--background)"
                rx="6"
            />
            {guard[2].length > 0 && (
                <rect
                    x="46"
                    y="22"
                    width={X(guard[2][guard[2].length - 1].x) - 46}
                    height="264"
                    fill="var(--destructive)"
                    opacity=".14"
                />
            )}
            <rect
                x={X(guard[0].x)}
                y="22"
                height="264"
                width={X(guard[1].x) - X(guard[0].x)}
                fill="var(--live)"
                opacity=".23"
            />
            {[-600, -400, -200, 0, 200, 400, 600].map((n) => (
                <g key={n}>
                    <path
                        d={'M46 ' + Y(n) + 'h688'}
                        stroke={n ? 'var(--border)' : 'var(--muted-foreground)'}
                    />
                    <text x="34" y={Y(n) + 5} textAnchor="end">
                        {n / 100}
                    </text>
                </g>
            ))}
            {[-4000, -3000, -2000, -1000, 0, 1000, 2000, 3000, 4000].map(
                (n) => (
                    <g key={n}>
                        <path
                            d={'M' + X(n) + ' 22v264'}
                            stroke="var(--border)"
                        />
                        <text x={X(n)} y="311" textAnchor="middle">
                            {n / 100}°
                        </text>
                    </g>
                )
            )}
            <text x="25" y="13">
                N
            </text>
            <text x="54" y="18">
                {t('Editor limit')} ±6 N
            </text>
            {compare && (
                <polyline
                    points={path(compare, direction)}
                    stroke="var(--muted-foreground)"
                    strokeWidth="2"
                    strokeDasharray="6 4"
                    fill="none"
                />
            )}
            {(['away', 'back'] as const).map((d) => (
                <polyline
                    key={d}
                    points={path(points, d, profile.strength / 100)}
                    stroke={colors[d]}
                    opacity={d === direction ? 1 : 0.55}
                    strokeWidth={d === direction ? 2.8 : 1.9}
                    fill="none"
                />
            ))}
            <polyline
                points={path(profile.points, direction)}
                stroke={colors[direction]}
                strokeDasharray="3 4"
                opacity=".55"
                fill="none"
            />
            <path
                d={'M' + X(cursor * 100) + ' 18v272'}
                stroke="var(--live)"
                strokeWidth="2.5"
            />
            <circle
                r="5"
                cx={X(cursor * 100)}
                cy={Y(
                    (forceAt(points, cursor * 100, direction) *
                        profile.strength) /
                        100
                )}
                fill="var(--live)"
            />
            {profile.points.map((p, i) => (
                <circle
                    key={i}
                    data-point={i}
                    cx={X(p.x)}
                    cy={Y(p[direction])}
                    r={i === selected ? 7 : 4.7}
                    strokeWidth="2"
                    fill={i === selected ? colors[direction] : 'var(--card)'}
                    stroke={
                        locked(p.x, guard)
                            ? 'var(--warning)'
                            : colors[direction]
                    }
                    className={
                        locked(p.x, guard)
                            ? 'cursor-not-allowed'
                            : 'cursor-grab'
                    }
                >
                    <title>
                        {(p.x / 100).toFixed(2)}° ·{' '}
                        {(p[direction] / 100).toFixed(2)} N
                    </title>
                </circle>
            ))}
        </svg>
    )
}
