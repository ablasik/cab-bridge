import { invoke } from '@tauri-apps/api/core'
import { z } from 'zod'

/** What the controller keeps itself (src-firmware/firmware/net.cpp). */
const leverConfigSchema = z.object({
    source: z.number(),
    points: z.number(),
    zone: z.number(),
    emergency: z.number(),
    brake: z.number().transform((v) => v === 1),
    /** What the motor of the lever imitates, S1 is 1. 0 are printed detents, also in older firmware. */
    feel: z.number().default(0),
    low: z.number(),
    neutral: z.number(),
    high: z.number()
})

const configSchema = z.object({
    /** Grows with every change of the settings. Older firmware does not say. */
    revision: z.number().optional(),
    board: z.string(),
    version: z.string(),
    layout: z.number(),
    levers: z.array(leverConfigSchema),
    feels: z.array(z.string()).default([])
})

const MOTOR_ORDERS = ['again', 'setup', 'update'] as const
const isMotorOrder = (order: string): order is MotorOrder =>
    (MOTOR_ORDERS as readonly string[]).includes(order)

const leverLiveSchema = z.object({
    raw: z.number(),
    status: z.number(),
    /** HapticLook in src-firmware/firmware/haptic_text.h, with its texts. */
    motorLook: z.number().default(0),
    motorText: z.string().default(''),
    motorFix: z.string().default(''),
    /** A newer firmware may offer more. */
    motorOrders: z
        .array(z.string())
        .transform((all) => all.filter(isMotorOrder))
        .default([])
})

const stateSchema = z.object({
    revision: z.number().optional(),
    levers: z.array(leverLiveSchema),
    /** The charger has 20 V and 3 A. Only the desk measures it. */
    lampSupply: z.boolean(),
    /** The USB-C controller of the desk answers and is set up. Firmware before 2.1.0 does not say. */
    powerBoard: z.boolean().default(true)
})

export type LeverConfig = z.output<typeof leverConfigSchema>
export type ControllerConfig = z.output<typeof configSchema>
export type ControllerLive = z.output<typeof stateSchema>
export type LeverLive = z.output<typeof leverLiveSchema>
export type MotorOrder = (typeof MOTOR_ORDERS)[number]
export type LeverPoint = 'low' | 'neutral' | 'high'

/** FIRMWARE_VERSION in src-firmware/firmware/app.h: what this app was made for. */
export const DESK_FIRMWARE = '2.3.0'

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
    notCalibrated: 4
} as const

/** Warnings and faults. The lever works without its notches then. */
export const motorNeedsHelp = (lever: LeverLive | undefined) =>
    (lever?.motorLook ?? 0) >= 3

export const controllerApi = {
    config: async () => configSchema.parse(await invoke('controller_config')),
    live: async () => stateSchema.parse(await invoke('controller_state')),
    /** The desk takes the whole lever: change the one it has now, and it refuses when that is old again. */
    setLever: async (
        lever: number,
        change: Partial<LeverConfig>
    ): Promise<void> => {
        const { levers, revision } = await controllerApi.config()
        const { zone, emergency, brake, feel } = { ...levers[lever], ...change }
        await invoke('set_lever', {
            lever,
            zone,
            emergency,
            brake,
            feel,
            revision
        })
    },
    orderMotor: (lever: number, order: MotorOrder): Promise<void> =>
        invoke('order_motor', { lever, order }),
    calibrate: (lever: number, point: LeverPoint): Promise<void> =>
        invoke('calibrate_lever', { lever, point })
}
