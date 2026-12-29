import type { TextKey } from './i18n.ts'
import { z } from 'zod'
import type { LeverConfig } from './controller.ts'
import type { curves } from './twin.ts'

// Integer centidegrees and centinewtons throughout the document and wire format.
export const end = 4444
const integer = (min: number, max: number) => z.number().int().min(min).max(max)
const angle = integer(-end, end)
const force = integer(-600, 600)
const knot = z.strictObject({ x: angle, away: force, back: force })
const detent = z.strictObject({
    x: angle,
    width: integer(100, 3000),
    force: integer(1, 400)
})
export const profileSchema = z
    .strictObject({
        version: z.literal(1),
        name: z.string().trim().min(1).max(64),
        base: integer(1, 10),
        strength: integer(25, 100),
        damping: integer(0, 100),
        friction: integer(0, 120),
        spring: integer(0, 10),
        points: z.array(knot).min(2).max(80),
        detents: z.array(detent).max(8)
    })
    .refine(
        (p) =>
            p.points[0].x === -end &&
            p.points[p.points.length - 1].x === end &&
            p.points.every((a, i) => !i || a.x > p.points[i - 1].x) &&
            p.detents.every((d) => Math.abs(d.x) + d.width / 2 <= end)
    )
export type Profile = z.infer<typeof profileSchema>
export type Knot = z.infer<typeof knot>
export type Direction = 'away' | 'back'
export type Preset = ReturnType<typeof curves>[number]
export type Sample = [number, number, number]
export type Library = { profiles: Profile[]; bindings: Record<string, string> }
export const libraryKey = 'dragonbridge.haptic-library.v1'
export const librarySchema = z
    .strictObject({
        profiles: z.array(profileSchema).max(160),
        bindings: z.record(z.string(), z.string())
    })
    .refine(
        (l) => new Set(l.profiles.map((p) => p.name)).size === l.profiles.length
    )
export const binding = (vehicle: string, side: number) =>
    JSON.stringify([vehicle, side])
export function fromPreset(p: Preset, name: string): Profile {
    return {
        version: 1,
        name,
        base: p.id,
        strength: 100,
        damping: 0,
        friction: 0,
        spring: 0,
        detents: [],
        points: p.points.map(({ x, y }) => ({
            x: Math.round(x * 100),
            away: Math.round(y * 100),
            back: Math.round(y * 100)
        }))
    }
}
export function forceAt(points: Knot[], x: number, key: Direction) {
    let i = 1
    while (i < points.length - 1 && points[i].x < x) i++
    const a = points[i - 1],
        b = points[i]
    return (
        a[key] +
        (b[key] - a[key]) * Math.max(0, Math.min(1, (x - a.x) / (b.x - a.x)))
    )
}
// Same integer truncation and endpoints as ForceCurve::fits on the Pico.
// Without the desk, use the preset's nearest restoring flank for the preview.
export function protectedRange(preset: Preset, lever?: LeverConfig) {
    const p = fromPreset(preset, '').points
    let at = 0
    if (preset.brake) at = end
    else if (preset.id === 4) at = -end
    else if (lever?.feel === preset.id && (lever.points & 7) === 7) {
        at = Math.trunc(
            ((lever.neutral - Math.trunc((lever.high + lever.low) / 2)) *
                (lever.high > lever.low ? 36000 : -36000)) /
                16000
        )
    } else {
        const roots = p.slice(1).flatMap((b, i) => {
            const a = p[i]
            return a.away > 0 && b.away <= 0
                ? [Math.round(a.x + ((b.x - a.x) * a.away) / (a.away - b.away))]
                : []
        })
        at = roots.sort((a, b) => Math.abs(a) - Math.abs(b))[0] ?? 0
    }
    const i = p.findIndex((point, i) => i > 0 && point.x >= at)
    const zone = Math.max(
        preset.id === 1 || preset.id === 8 ? 145 : 0,
        lever?.feel === preset.id ? Math.round(lever.emergency * 10) : 0
    )
    const last = -end + Math.max(zone, 145) * 9 + 200
    const protectedBrake =
        zone || preset.brake
            ? p.slice(0, p.findIndex((v) => v.x >= last) + 1)
            : []
    return [
        p[i === -1 ? p.length - 2 : i - 1],
        p[i === -1 ? p.length - 1 : i],
        protectedBrake
    ] as const
}
export type Range = ReturnType<typeof protectedRange>
export function compile(profile: Profile, guard: Range) {
    const [lo, hi, brake] = guard
    const boundary = brake.length ? brake[brake.length - 1].x : null
    const xs = new Set(profile.points.map((a) => a.x))
    for (const d of profile.detents) {
        for (const i of [-2, -1, 0, 1, 2])
            xs.add(d.x + Math.round((i * d.width) / 4))
    }
    const points = [...xs]
        .sort((a, b) => a - b)
        .map((x) => {
            // Spring pulls towards the protected interval. It does not shift neutral.
            let bias =
                (-profile.spring * (x - Math.min(hi.x, Math.max(lo.x, x)))) /
                100
            for (const d of profile.detents) {
                const t = ((x - d.x) * 2) / d.width
                bias -=
                    Math.sign(t) *
                    d.force *
                    Math.max(0, 1 - Math.abs(2 * Math.abs(t) - 1))
            }
            const fade =
                boundary === null
                    ? 1
                    : Math.min(1, Math.max(0, (x - boundary) / 700))
            bias *= fade
            const friction =
                profile.friction * Math.min(1, (end - Math.abs(x)) / 200) * fade
            return {
                x,
                away: Math.round(
                    forceAt(profile.points, x, 'away') + bias - friction
                ),
                back: Math.round(
                    forceAt(profile.points, x, 'back') + bias + friction
                )
            }
        })
    const error = validate(points, guard)
    return {
        points,
        error,
        wire: points.map((p) => [p.x, p.away, p.back] as Sample)
    }
}
export function validate(
    points: Knot[],
    [lo, hi, brake]: Range
): TextKey | null {
    if (
        brake.some(
            (a, i) =>
                a.x !== points[i]?.x ||
                a.away !== points[i]?.away ||
                a.back !== points[i]?.back
        )
    )
        return 'Keep the emergency braking segment'
    if (points.length > 80) return 'Too many points'
    if (points[0].away < 0 || points[points.length - 1].back > 0)
        return 'Force points outside travel'
    if (!points.some((p) => p.x === lo.x) || !points.some((p) => p.x === hi.x))
        return 'Keep the original neutral segment'
    for (const [i, p] of points.entries()) {
        if (p.away > p.back || p.back - p.away > 300)
            return 'Check directional resistance'
        if (p.away < -600 || p.back > 600) return 'Force exceeds 6 N'
        if (p.x >= lo.x && p.x <= hi.x) {
            const span = hi.x - lo.x
            if (
                Math.abs(
                    (p.away + p.back - 2 * lo.away) * span -
                        2 * (hi.away - lo.away) * (p.x - lo.x)
                ) > span
            )
                return 'Keep the original neutral segment'
        }
        if (i) {
            const a = points[i - 1],
                dx = p.x - a.x
            for (const dy of [p.away - a.away, p.back - a.back]) {
                if (dx <= 0 || 10 * dy < -24 * dx || 10 * dy > 38 * dx)
                    return 'Slope too steep'
            }
        }
    }
    return null
}

export function sampleForce(points: Knot[], x: number, speed: number) {
    const a = forceAt(points, x, 'away'),
        b = forceAt(points, x, 'back')
    return (a + b + (a - b) * Math.max(-1, Math.min(1, speed / 2.4))) / 200
}
// Free response at the grip. x in degrees, velocity in rad/s. Integrate with
// small fixed substeps so contact with a stop cannot depend on the refresh rate.
export function release(
    points: Knot[],
    p: Profile,
    x: number,
    velocity: number,
    seconds: number
) {
    const n = Math.ceil(Math.min(0.05, seconds) * 1000)
    const dt = Math.min(0.05, seconds) / n
    for (let i = 0; i < n; i++) {
        const torque =
            (0.105 * sampleForce(points, x * 100, velocity) * p.strength) / 100
        const drag = 0.03 * (0.75 + (0.25 * p.damping) / 100)
        velocity +=
            (dt * (torque - drag * velocity)) / (0.00086 + 0.0000057 * 16)
        x += (dt * velocity * 180) / Math.PI
        if (Math.abs(x) > 44.3) {
            x = Math.sign(x) * 44.3
            velocity = 0
        }
    }
    return { x, velocity }
}

// A newly added stable equilibrium on the traction side should be explicit.
export function extraRest(points: Knot[], base: Preset, guard: Range) {
    if (base.brake) return false
    const roots = (knots: Knot[]) =>
        knots.slice(1).flatMap((b, i) => {
            const a = knots[i],
                y0 = a.away + a.back,
                y1 = b.away + b.back
            return y0 > 0 && y1 <= 0
                ? [a.x + ((b.x - a.x) * y0) / (y0 - y1)]
                : []
        })
    const original = roots(fromPreset(base, '').points)
    return roots(points).some(
        (x) => x > guard[1].x && !original.some((r) => Math.abs(r - x) < 50)
    )
}
