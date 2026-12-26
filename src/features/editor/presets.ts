import type { TextKey } from '@/lib/i18n'

/** Starting values for a lever in the editor, by its type. */
export const PRESETS: {
    manipulatorType: string
    label: TextKey
    name: TextKey
    outputMin: number
    outputMax: number
    steps: number
    stepLabels: TextKey[]
}[] = [
    {
        manipulatorType: 'universal',
        label: 'Throttle EU07 (0–43)',
        name: 'Throttle',
        outputMin: 0,
        outputMax: 43,
        steps: 43,
        stepLabels: []
    },
    {
        manipulatorType: 'universal',
        label: 'Shunt Regulator (0–6)',
        name: 'Shunt Regulator',
        outputMin: 0,
        outputMax: 6,
        steps: 6,
        stepLabels: []
    },
    {
        manipulatorType: 'universal',
        label: 'AFB (0.0–1.0)',
        name: 'AFB',
        outputMin: 0,
        outputMax: 1,
        steps: 0,
        stepLabels: []
    },
    {
        manipulatorType: 'kombihebel',
        label: 'Drive/Brake (−1 to 1)',
        name: 'Drive/Brake',
        outputMin: -1,
        outputMax: 1,
        steps: 0,
        stepLabels: []
    },
    {
        manipulatorType: 'stepped',
        label: 'Train Brake EU07 (9 pos)',
        name: 'Train Brake',
        outputMin: 0,
        outputMax: 8,
        steps: 9,
        stepLabels: [
            'Off',
            'Fill',
            'Drive',
            'Initial',
            'Stage 1',
            'Stage 2',
            'Full Svc',
            'Re-apply',
            'Emergency'
        ]
    },
    {
        manipulatorType: 'stepped',
        label: 'Brake Valve generic (12 pos)',
        name: 'Brake Valve',
        outputMin: 0,
        outputMax: 11,
        steps: 12,
        stepLabels: [
            'Release',
            'Running',
            'Lap',
            'Apply 1',
            'Apply 2',
            'Apply 3',
            'Apply 4',
            'Apply 5',
            'Apply 6',
            'Apply 7',
            'Full Svc',
            'Emergency'
        ]
    }
]
