import type { TextKey } from '@/lib/i18n'
import hero from './hero.webp'
import panel from './panel.webp'

const frames = (files: Record<string, string>) =>
    Object.keys(files)
        .sort()
        .map((name) => files[name])

/** From full brake to full throttle. */
const drive = frames(
    import.meta.glob<string>('./lever*.webp', {
        eager: true,
        import: 'default'
    })
)
/** The six positions of the train brake, from released to emergency. */
const brake = frames(
    import.meta.glob<string>('./brake*.webp', {
        eager: true,
        import: 'default'
    })
)

export const PICTURES = { hero, panel, drive, brake }

/** Places in percent of the hero picture, moved a little so the labels cover nothing important. */
export const HERO_PLACES = {
    drive: [20, 18.5],
    screen: [42, 9],
    brake: [68, 7.5],
    buttons: [49.5, 57]
} as const

/** The buttons of the desk by their number in the protocol (docs/SERIAL-PROTOCOL.md), on the panel picture. */
export const DESK_BUTTONS: {
    index: number
    name: TextKey
    x: number
    y: number
}[] = [
    { index: 2, name: 'Direction back', x: 8.2, y: 18.11 },
    { index: 1, name: 'Direction neutral', x: 15.57, y: 18.11 },
    { index: 0, name: 'Direction forward', x: 22.95, y: 18.11 },
    { index: 38, name: 'Pantographs up', x: 76.83, y: 18.11 },
    { index: 37, name: 'Main switch', x: 84.21, y: 18.11 },
    { index: 36, name: 'Pantographs down', x: 91.58, y: 18.11 },
    { index: 60, name: 'Spring brake', x: 35.25, y: 48.35 },
    { index: 61, name: 'Release the brake', x: 45.08, y: 48.35 },
    { index: 62, name: 'Cruise control', x: 54.92, y: 48.35 },
    { index: 63, name: 'Shunting mode', x: 64.75, y: 48.35 },
    { index: 11, name: 'ETCS', x: 35.25, y: 63.54 },
    { index: 3, name: 'Doors left', x: 45.08, y: 63.54 },
    { index: 4, name: 'Close doors', x: 54.92, y: 63.54 },
    { index: 5, name: 'Doors right', x: 64.75, y: 63.54 },
    { index: 6, name: 'SHP and CA', x: 35.25, y: 78.72 },
    { index: 8, name: 'Horn 1', x: 45.08, y: 78.72 },
    { index: 10, name: 'Horn 2', x: 54.92, y: 78.72 },
    { index: 7, name: 'Sand', x: 64.75, y: 78.72 }
]
