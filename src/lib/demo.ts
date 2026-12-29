import { clamp, rings } from './twin.ts'
export const atRest = () => ({
    axes: [0.5, 0],
    turns: [0, 0],
    pressed: [] as number[],
    lit: [1, 60]
})
export type DemoState = ReturnType<typeof atRest>

// Repeating 24-second bench sequence. The samples are illustrative and never
// enter the serial, profile editor or MQTT stores.
export function sample(seconds: number): DemoState {
    const t = seconds % 24
    const drive = t < 4 ? t / 4 : t < 8 ? 1 : t < 12 ? (12 - t) / 4 : 0
    const brake = clamp(Math.min((t - 13) / 4, (22 - t) / 3))
    const lit =
        t < 2 ? [1, 60, 3] : t < 12 ? [0, 37, 38] : t < 20 ? [0, 6] : [1, 60, 5]
    return {
        axes: [0.5 + drive * 0.5, brake],
        turns: [Math.floor(t / 2), Math.floor(t)],
        lit,
        pressed: t % 1 < 0.32 ? [lit[Math.floor(t) % lit.length]] : []
    }
}
export function press(state: DemoState, id: number) {
    if (id === -1 || id === -2)
        return {
            ...state,
            turns: state.turns.map((v, i) => (i === -1 - id ? (v + 1) % 24 : v))
        }
    if (!rings.includes(id)) return state
    const lit =
        id < 3
            ? [...state.lit.filter((n) => n > 2), id]
            : state.lit.includes(id)
              ? state.lit.filter((n) => n !== id)
              : [...state.lit, id]
    return { ...state, pressed: [id], lit }
}
