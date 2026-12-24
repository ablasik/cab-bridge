import type { ControllerState } from './controller'
import type { ControllerProfile } from './profile'

export interface SimulatorState {
    gauges: Record<string, number>
    lamps: Record<string, boolean>
    timestamp: number
}

export const DEFAULT_SIMULATOR_STATE: SimulatorState = {
    gauges: {},
    lamps: {},
    timestamp: 0
}

export interface ControllerStatePayload {
    state: ControllerState
    rawAxes: number[]
    /** Power stays off after a lost link until the lever passes through zero. */
    driveHeld: boolean
}

export interface SimulatorStatePayload {
    state: SimulatorState
}

export interface SerialRawPayload {
    direction: string
    message: string
}

export interface SerialConnectionPayload {
    connected: boolean
    port: string | null
}

export interface MqttConnectionPayload {
    connected: boolean
}

export interface ProfileChangedPayload {
    profile: ControllerProfile
}
