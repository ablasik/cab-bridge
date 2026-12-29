import { invoke } from '@tauri-apps/api/core'
import { z } from 'zod'

/** What the controller keeps itself (src-firmware/firmware/net.cpp). */
const leverConfigSchema = z.object({
    source: z.number(),
    points: z.number(),
    zone: z.number(),
    emergency: z.number(),
    brake: z.number().transform((v) => v === 1),
    low: z.number(),
    neutral: z.number(),
    feel: z.number().optional(),
    strength: z.number().optional(),
    damping: z.number().optional(),
    high: z.number()
})

const configSchema = z.object({
    /** Grows with every change of the settings. Older firmware does not say. */
    revision: z.number().optional(),
    board: z.string(),
    version: z.string(),
    layout: z.number(),
    gamepad: z.number().optional(),
    levers: z.array(leverConfigSchema)
})

const stateSchema = z.object({
    customMask: z.number().optional(),
    trialMask: z.number().optional(),
    revision: z.number().optional(),
    levers: z.array(
        z.object({
            value: z.number().optional(),
            raw: z.number(),
            status: z.number(),
            motor: z.number().optional(),
            fault: z.number().optional(),
            temperature: z.number().optional()
        })
    ),
    vehicle: z
        .object({
            selected: z.number(),
            mode: z.number(),
            rows: z.array(z.tuple([z.string(), z.string()])).max(7)
        })
        .optional(),
    menuTurn: z.number().optional(),
    lightTurn: z.number().optional(),
    knobPush: z.number().optional(),
    playing: z.boolean().optional(),
    sweeping: z.boolean().optional(),
    portMv: z.number().optional(),
    weakFive: z.boolean().optional(),
    lampVolts: z.boolean().optional(),
    lampShort: z.boolean().optional(),
    lost: z.number().optional(),
    lights: z.string().optional(),
    /** The charger has 20 V and 1.5 A, for lamps and motors. Only the desk measures it. */
    lampSupply: z.boolean(),
    /** The USB-C controller of the desk answers and is set up. Firmware before 2.1.0 does not say. */
    powerBoard: z.boolean().default(true)
})

export type LeverConfig = z.output<typeof leverConfigSchema>
export type ControllerConfig = z.output<typeof configSchema>
export type ControllerLive = z.output<typeof stateSchema>
export type LeverPoint = 'low' | 'neutral' | 'high'

/** FIRMWARE_VERSION in src-firmware/firmware/app.h: what this app was made for. */
export const DESK_FIRMWARE = '3.3.0'

export function versionProblem(firmware: string) {
    const [theirs, ours] = [firmware, DESK_FIRMWARE].map((v) =>
        v.split('.').map(Number)
    )
    for (let i = 0; i < 3; i++) {
        const difference = (theirs[i] || 0) - (ours[i] || 0)
        if (difference) return difference < 0 ? 'oldFirmware' : 'oldApp'
    }
    return null
}

/** Layout::Platform in src-firmware/firmware/config.h. */
export const DESK_LAYOUT = 1

/** LeverStatus in src-firmware/firmware/inputs.h. */
export const LEVER_STATUS = {
    off: 0,
    ok: 1,
    noSensor: 2,
    noMagnet: 3,
    notCalibrated: 4,
    /** A lever with a motor does not know its angle yet. */
    searching: 5,
    /** Its module gets no 20 V. */
    noPower: 6
} as const

/** What the desk says is wrong with it. A lever that moves by itself comes before one that does not work. */
export function deskProblem(state: ControllerLive) {
    const find = (status: number) =>
        state.levers.findIndex((l) => l.status === status)
    if (!state.powerBoard) return 'powerBoard'
    if (state.lampShort || state.weakFive) return 'supplyFault'
    if (!state.lampSupply) return 'weakCharger'
    if (find(LEVER_STATUS.searching) >= 0) return 'searching'
    if (find(LEVER_STATUS.noSensor) >= 0) return 'noSensor'
    const calibrate = find(LEVER_STATUS.notCalibrated)
    if (calibrate >= 0) return { calibrate }
    if (state.levers.some((l) => l.fault)) return 'motorFault'
    return null
}

export const controllerApi = {
    stopCurve: (lever: number) =>
        invoke<void>('set_curve', {
            request: {
                lever,
                mode: 'stop',
                revision: 0,
                base: 0,
                strength: 0,
                damping: 0,
                points: []
            }
        }),
    curve: (request: {
        lever: number
        revision: number
        mode: 'apply' | 'trial' | 'stop'
        base: number
        strength: number
        damping: number
        points: number[][]
    }) => invoke<void>('set_curve', { request }),
    haptics: (
        lever: number,
        feel: number,
        strength: number,
        damping: number,
        revision: number
    ) =>
        invoke<void>('set_haptics', {
            lever,
            feel,
            strength,
            damping,
            revision
        }),
    lamps: (enabled: boolean) => invoke<void>('test_lamps', { enabled }),
    config: async () => configSchema.parse(await invoke('controller_config')),
    live: async () => stateSchema.parse(await invoke('controller_state')),
    /** The desk takes the whole lever: change the one it has now, and it refuses when that is old again. */
    setLever: async (
        lever: number,
        change: Partial<LeverConfig>
    ): Promise<void> => {
        const { levers, revision } = await controllerApi.config()
        const { zone, emergency, brake } = { ...levers[lever], ...change }
        await invoke('set_lever', {
            lever,
            zone,
            emergency,
            brake,
            revision
        })
    },
    calibrate: (lever: number, point: LeverPoint): Promise<void> =>
        invoke('calibrate_lever', { lever, point })
}
