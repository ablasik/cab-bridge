import type {
    ButtonFunction,
    ButtonMapping,
    ControllerProfile
} from '../types/profile'

export const functionKey = (f: ButtonFunction) => `${f.mqttTopic}=${f.valueOn}`

function withoutIndex(button: ButtonMapping): ButtonFunction {
    const { index: _index, ...rest } = button
    return rest
}

/** What the screen can press, a button can press too. A switch on the screen has no button to match. */
const fromScreen = (profile: ControllerProfile): ButtonFunction[] =>
    profile.screenControls
        .filter((c) => c.type === 'momentary')
        .map((c) => ({
            name: c.label,
            type: 'Momentary',
            mqttTopic: c.mqttTopic,
            valueOff: c.options[0].value,
            valueOn: c.options[1].value
        }))

function unique(functions: ButtonFunction[]): ButtonFunction[] {
    const seen = new Set<string>()
    return functions.filter((f) => {
        const key = functionKey(f)
        return !seen.has(key) && seen.add(key)
    })
}

/** Everything a button can do on this vehicle. */
export const allFunctions = (profile: ControllerProfile): ButtonFunction[] =>
    unique([
        ...profile.buttons.filter((b) => b.mqttTopic).map(withoutIndex),
        ...(profile.functions ?? []),
        ...fromScreen(profile)
    ])

/** Give a button another function, or none. A function that loses its last button stays in the profile. */
export function assignButton(
    profile: ControllerProfile,
    index: number,
    next: ButtonFunction | null
): ControllerProfile {
    const others = profile.buttons.filter((b) => b.index !== index)
    const buttons = next ? [...others, { index, ...next }] : others
    buttons.sort((a, b) => a.index - b.index)
    const kept = new Set(
        [...buttons, ...fromScreen(profile)].map((f) => functionKey(f))
    )
    return {
        ...profile,
        buttons,
        functions: allFunctions(profile).filter(
            (f) => !kept.has(functionKey(f))
        )
    }
}

/** Two levers swap what they do, so no function gets lost and none exists twice. */
export const assignLever = (
    profile: ControllerProfile,
    lever: number,
    from: number
): ControllerProfile => ({
    ...profile,
    axes: profile.axes.map((a) =>
        a.index === from
            ? { ...a, index: lever }
            : a.index === lever
              ? { ...a, index: from }
              : a
    )
})

/** A lamp lights up in one button at a time. */
export const assignLamp = (
    profile: ControllerProfile,
    lamp: number,
    button: number | undefined
): ControllerProfile => ({
    ...profile,
    leds: profile.leds.map((l) => (l.index === lamp ? { ...l, button } : l))
})
