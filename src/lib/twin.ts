import { cruiseTravel, cruiseFromStop } from './lever.ts'
import type { ControllerConfig, ControllerLive } from './controller.ts'
import type { SimulatorState } from '../types/events.ts'
import type { ControllerProfile } from '../types/profile.ts'

export const rings = [
    3, 4, 5, 8, 10, 7, 6, 11, 60, 61, 62, 63, 2, 1, 0, 38, 37, 36
]
const colors: Record<string, string> = {
    red: '#ff414a',
    orange: '#ff9822',
    yellow: '#ffda35',
    green: '#50ef91',
    blue: '#49b8ff',
    white: '#ffffff'
}
export const clamp = (n: number) => Math.max(0, Math.min(1, n))
export const bit = (hex: string, i: number) =>
    !!(parseInt(hex[hex.length - 1 - (i >> 2)] ?? '0', 16) & (1 << (i & 3)))
export function slots(config: ControllerConfig | null) {
    return config
        ? [6, 10].map((start) => {
              const first = config.levers.findIndex((l) => l.source === start)
              return first < 0
                  ? config.levers.findIndex((l) => l.source === start + 1)
                  : first
          })
        : [0, 1]
}
export function position(
    index: number,
    axes: number[],
    config: ControllerConfig | null,
    live: ControllerLive | null
) {
    const l = config?.levers[index],
        reading = live?.levers[index]
    if (l && reading && config?.revision === live?.revision) {
        if (reading.status !== 1) return null
        if (l.high !== l.low)
            return clamp((reading.raw - l.low) / (l.high - l.low))
    }
    const raw = axes[index]
    return raw >= 0
        ? clamp((l && cruiseFromStop(l) ? cruiseTravel(raw) : raw) / 16383)
        : null
}
export function angle(value: number | null, brake: boolean) {
    return value === null ? 0 : (brake ? 1 : -1) * (value - 0.5) * 88.6
}
export function dashboard(
    p: ControllerProfile | null,
    s: SimulatorState | null,
    mask?: string
) {
    const lights: Record<number, string> = {}
    const leds = p?.leds ?? []
    const first = leds[0]?.mqttTopic.includes('shp') ? 0 : 2
    const lamps = leds.map((l) => {
        const on = !!s?.lamps[l.mqttTopic],
            color = colors[l.color] ?? colors.white
        if (l.button !== undefined && rings.includes(l.button) && on)
            lights[l.button] = color
        return { name: l.name, on, color }
    })
    if (mask !== undefined)
        for (const n of rings) {
            if (bit(mask, n)) lights[n] ??= colors.white
            else delete lights[n]
        }
    const gauges = (p?.gauges ?? []).slice(0, 3).map((g) => {
        const v = s?.gauges[g.mqttTopic]
        if (v === undefined || !Number.isFinite(v))
            return { name: g.name, value: '—', part: 0, color: '#677284' }
        const zone =
            g.zones.find((z) => v <= z.hi) ?? g.zones[g.zones.length - 1]
        return {
            name: g.name,
            value: v.toFixed(g.decimals) + ' ' + g.unit,
            part: g.max > g.min ? clamp((v - g.min) / (g.max - g.min)) : 0,
            color:
                zone?.severity === 'critical'
                    ? colors.red
                    : zone?.severity === 'warning'
                      ? colors.yellow
                      : colors.green
        }
    })
    return { lights, lamps: lamps.slice(0, 8 - first), gauges }
}
export type Dashboard = ReturnType<typeof dashboard> & {
    vehicle?: ControllerLive['vehicle']
}

// Keep the preview on the same centidegree and centinewton table as the motor.
export function curves(header: string) {
    return Array.from(
        header.matchAll(/\{"([^"]+)", "([^"]+)", FEEL_S(\d+),([^}]+)\}/g),
        ([, pl, en, id, tail]) => {
            const line = header.split('FEEL_S' + id + '[] = ')[1].split(';')[0]
            const points = Array.from(
                line.matchAll(/\{(-?\d+),\s*(-?\d+)\}/g),
                ([, x, y]) => ({ x: Number(x) / 100, y: Number(y) / 100 })
            )
            return {
                id: Number(id),
                pl,
                en,
                brake: tail.includes('true'),
                points
            }
        }
    )
}
