import type { TextKey } from './i18n'

const LAMP_COLORS = ['red', 'orange', 'yellow', 'green', 'blue', 'white']

/** Color of a lamp in a button or on the screen of the desk. */
export const lampColor = (color: string) =>
    `var(--lamp-${LAMP_COLORS.includes(color) ? color : 'white'})`

/** Button types as the backend and profile schema spell them. */
export const BUTTON_TYPES: { value: string; label: TextKey }[] = [
    { value: 'Momentary', label: 'Momentary' },
    { value: 'Toggle', label: 'Toggle' },
    { value: 'ThreePositionUp', label: '3-position, up' },
    { value: 'ThreePositionDown', label: '3-position, down' },
    { value: 'Set', label: 'Only when pressed' },
    { value: 'Switch', label: 'On and off in turns' }
]

export function buttonTypeToLabel(type: string): TextKey {
    return (
        BUTTON_TYPES.find((b) => b.value.toLowerCase() === type.toLowerCase())
            ?.label ?? 'Momentary'
    )
}

export const MANIPULATOR_TYPES: { value: string; label: TextKey }[] = [
    { value: 'universal', label: 'Universal' },
    { value: 'kombihebel', label: 'Kombihebel' },
    { value: 'stepped', label: 'Stepped' }
]

export const manipulatorLabel = (type: string): TextKey =>
    MANIPULATOR_TYPES.find((m) => m.value === type)?.label ?? 'Universal'
