import type { ControllerProfile } from '../types/profile'
import type { SimulatorState } from '../types/events'

/** Lamps and gauges of the vehicle that the game never reported, by their names. */
export function unreported(
    profile: Pick<ControllerProfile, 'leds' | 'gauges'>,
    state: SimulatorState
): string[] {
    const missing = [...profile.leds, ...profile.gauges].filter(
        (item) => item.mqttTopic && !(item.mqttTopic in state.gauges)
    )
    return [...new Set(missing.map((item) => item.name))]
}
