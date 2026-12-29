// Which parts of the 3D model belong to which step of docs/2-build.mdx. The text itself is read from that file.
// A part is picked by the path of its node, see hardware/platform/cad/guide.py. Directions: x right, y to the rear, z up, in mm.
type Way = [number, number, number]
export type Move = { parts: RegExp; from: Way }
export type Step = {
    add?: Move[]
    /** Shown on their own on the bench, they join the desk in a later step. */
    bench?: Move[]
    /** Look from here. */
    view?: Way
    /** Drawn see-through, because they hide the work. */
    through?: RegExp
}
export type Chapter = {
    /** Heading in docs/2-build.mdx. */
    section: string
    /** Goes on with the desk of the chapter before, else it starts on an empty bench. */
    onDesk?: boolean
    base?: RegExp
    steps: Step[]
}

const M = 'Lever module/Lever mechanism/'
const at = (source: string, from: Way): Move => ({
    parts: new RegExp(`^(${source})`),
    from
})
const LEFT: Way = [-90, 0, 0]
const RIGHT: Way = [90, 0, 0]
const UP: Way = [0, 0, 90]
const DOWN: Way = [0, 0, -90]
const REAR: Way = [0, 90, 0]
// The plates of display and buttons lean by about 41 and 57 degrees.
const FACE: Way = [0, -60, 70]
const BEHIND: Way = [0, 60, -70]

const FROM_LEFT: Way = [-1, -0.9, 0.7]
const FROM_RIGHT: Way = [1, -0.9, 0.7]
const FROM_REAR: Way = [-0.7, 1, 0.7]
const FROM_BELOW: Way = [0.6, -0.8, -0.9]

const lever = (module: string, kit: string) =>
    `${module}/Lever mechanism|${module}/Lever arm|${kit}/`
const screws = (module: string, numbers: string) =>
    `${module}/Screw M3x10 DIN7991 lever${numbers}$`

export const CHAPTERS: Chapter[] = [
    {
        section: 'Lever mechanism (twice)',
        steps: [
            {
                add: [at(`${M}Frame`, [0, 0, 0])],
                bench: [at(`${M}(Friction pad|Lever arm/Rotor)`, [0, 0, 120])]
            },
            {
                add: [
                    at(`${M}Bearing 608 left`, LEFT),
                    at(`${M}Bearing 608 right`, RIGHT)
                ]
            },
            {
                add: [
                    at(`${M}Lever arm/Spacer (left|right)`, UP),
                    at(`${M}Friction pad`, UP)
                ],
                through: /Frame/
            },
            {
                bench: [
                    at(`${M}Lever arm/Rotor`, [0, 0, 0]),
                    at(`${M}Lever arm/Insert M8`, UP)
                ]
            },
            {
                add: [
                    at(`${M}(Lever arm/(Rotor|Insert M8)|Belt)`, UP),
                    at(`${M}Lever arm/Shoulder screw`, RIGHT),
                    at(
                        `${M}(Lever arm/(Spacer nut|Washer M6|Lock nut M6)|Spring plunger)`,
                        LEFT
                    ),
                    at(`${M}Lever arm/Set screw`, REAR)
                ],
                view: FROM_LEFT
            },
            {
                bench: [
                    at(`${M}(Motor 17HS|Cable temperature)`, [0, 0, 0]),
                    at('Drive kit/Motor drive', RIGHT)
                ],
                view: FROM_RIGHT
            },
            {
                add: [
                    at(
                        `${M}(Motor 17HS|Cable temperature)|Drive kit/Motor drive`,
                        LEFT
                    ),
                    at(
                        `${M}(Screw M3x12 DIN912 motor|Washer M3 DIN9021)`,
                        RIGHT
                    )
                ],
                view: [1, 0.7, 0.7],
                through: /Frame/
            },
            {
                add: [at(`${M}(Screw M5x25|Nut M5)`, REAR)],
                view: FROM_REAR
            },
            {
                add: [
                    at(`${M}Guide|Drive kit/Panel N1`, UP),
                    at(`${M}(Insert M3 lug|Screw M3x12 DIN912 lug)`, DOWN),
                    at(`${M}Washer M3 DIN125 lug`, DOWN)
                ]
            },
            {
                add: [
                    at(`${M}Lever arm/Stem`, [0, 0, 60]),
                    at('Drive kit/Grip G3/Grip G3 T', [0, 0, 100]),
                    at(`${M}Lever arm/(Washer M8|Disc springs)`, [0, 0, 130]),
                    at(`${M}Lever arm/Screw M8x100`, [0, 0, 180]),
                    at('Drive kit/Grip G3/Grip G3 cap', [0, 0, 210])
                ],
                through: /Grip G3 T/
            },
            {
                add: [at(`${M}Cable (motor|encoder)`, UP)],
                view: FROM_REAR
            },
            { view: FROM_REAR }
        ]
    },
    {
        section: 'Control panel',
        steps: [
            {
                add: [
                    at('Control module/Control panel/Panel N8', [0, 0, 0]),
                    at('Control module/Control panel/Alerter ring', [0, 0, 40]),
                    at('Control module/Control panel/Button .*(body|ring)', UP),
                    at('Control module/Control panel/Button .*nut', DOWN)
                ]
            },
            {
                add: [at('Control module/Panel electronics/Panel board', DOWN)],
                view: FROM_BELOW
            },
            {
                add: [at('Control module/Panel electronics/Screw', DOWN)],
                view: FROM_BELOW
            },
            {
                add: [at('Control module/Cable button panel', DOWN)],
                view: FROM_BELOW
            }
        ]
    },
    {
        section: 'Display unit',
        steps: [
            {
                add: [
                    at('Control module/Display plate and holders$', [0, 0, 0]),
                    at(
                        'Control module/Display plate and holders/Display legend',
                        [0, 0, 0]
                    ),
                    at('Control module/Display unit/LCD', BEHIND),
                    at(
                        'Control module/Display plate and holders/(Display holder|Screw M2x6 DIN912 display holder)',
                        [0, 100, -115]
                    )
                ],
                view: FROM_REAR
            },
            {
                add: [
                    at(
                        'Control module/(Knob electronics|Display plate and holders/Screw M2x6 DIN912 knob board)',
                        BEHIND
                    ),
                    at(
                        'Control module/Display unit/Encoder (B|lights$)',
                        BEHIND
                    ),
                    at('Control module/Display unit/Encoder .*washer', FACE),
                    at('Control module/Display unit/Encoder .*nut', FACE),
                    at('Control module/Display unit/Knob', [0, -90, 105])
                ]
            },
            {
                add: [
                    at('Control module/(Cable display|Ribbon display)', BEHIND)
                ],
                view: FROM_REAR
            },
            {
                add: [
                    at('Control module/Control housing/Control top', BEHIND),
                    at('Control module/Display unit/Screw M2x6', [0, 110, -125])
                ],
                through: /Control top/
            }
        ]
    },
    {
        section: 'Button plates (direction and start)',
        steps: [
            {
                add: [
                    at(
                        '(Direction|Start) plate/(Direction|Start) plate',
                        [0, 0, 0]
                    ),
                    at('(Direction|Start) plate/Button .*(body|ring)', FACE),
                    at('(Direction|Start) plate/Button .*nut', BEHIND)
                ]
            },
            {
                add: [
                    at('(Direction|Start) plate/Direction board', BEHIND),
                    at(
                        '(Direction|Start) plate/Screw M2x6 DIN912 board',
                        [0, 90, -105]
                    )
                ],
                view: FROM_REAR
            },
            {
                add: [at('Lever module(:2)?/Cable buttons', BEHIND)],
                view: FROM_REAR
            }
        ]
    },
    {
        section: 'Left lever module',
        base: /^Lever module\/(Lever housing\/Housing|Insert M3 lever)/,
        steps: [
            {
                add: [
                    at('End cheek left|Screw M3x14 DIN7991 cheek', LEFT),
                    at('Lock nut M3 DIN985 cheek', RIGHT)
                ],
                through: /Housing/
            },
            {
                add: [
                    at('Lever module/Lever electronics', RIGHT),
                    at('Lever module/Screw M2x6 DIN912 lever board', RIGHT)
                ],
                view: FROM_RIGHT
            },
            { add: [at('Ribbon left', RIGHT)], view: FROM_RIGHT },
            {
                add: [at('Direction plate/|Lever module/Cable buttons', FACE)],
                view: FROM_RIGHT
            },
            {
                add: [
                    at('Lever module/Lever housing/Side cover', RIGHT),
                    at(screws('Lever module', '(:2)?'), [140, 0, 0]),
                    at(screws('Lever module', ':[34]'), DOWN)
                ],
                view: FROM_RIGHT
            },
            {
                add: [at('Lever module/Lever housing/Rubber foot', DOWN)],
                view: FROM_BELOW
            },
            {
                add: [
                    at(lever('Lever module', 'Drive kit'), [0, 0, 170]),
                    at(screws('Lever module', ':[5-8]'), [0, 0, 210]),
                    at(screws('Lever module', ':(9|1[0-4])'), DOWN)
                ],
                through: /Housing|Side cover/
            }
        ]
    },
    {
        section: 'Control module',
        onDesk: true,
        steps: [
            {
                add: [
                    at(
                        'Control module/(Control housing$|Insert M3 control)',
                        [160, 0, 0]
                    )
                ],
                view: FROM_RIGHT
            },
            {
                add: [
                    at(
                        '(Screw M3x10 DIN912|Washer M3 DIN125) joint(:[234])?$',
                        RIGHT
                    )
                ],
                view: FROM_RIGHT,
                through: /Control housing$/
            },
            {
                add: [at('Control module/Ballast box', [0, 0, 110])],
                through: /Control housing$/
            },
            {
                add: [at('Control module/Main electronics', [0, -40, 110])],
                view: FROM_RIGHT
            },
            { view: FROM_BELOW },
            { view: FROM_RIGHT, through: /Control housing$/ },
            {
                add: [
                    at('Ribbon right', UP),
                    at(
                        'Control module/Control housing/Control side cover',
                        RIGHT
                    ),
                    at(
                        'Control module/Screw M3x10 DIN7991 control(:2)?$',
                        [140, 0, 0]
                    ),
                    at(
                        'Control module/(Screw M3x10 DIN7991 control:[34]$|Control housing/Rubber foot)',
                        DOWN
                    )
                ],
                view: FROM_RIGHT
            },
            {
                add: [
                    at(
                        'Control module/(Control housing/Control top|Display|Knob|Cable display|Ribbon display)',
                        [0, 0, 120]
                    ),
                    at(
                        'Control module/Screw M3x10 DIN7991 control:1[12]$',
                        REAR
                    )
                ]
            },
            {
                add: [
                    at(
                        'Control module/(Control panel|Panel electronics|Cable button panel)',
                        [0, 0, 110]
                    )
                ]
            },
            {
                add: [
                    at('Control module/Screw M3x10 DIN7991 control:[5-8]$', UP)
                ]
            }
        ]
    },
    {
        section: 'Right lever module',
        onDesk: true,
        steps: [
            {
                add: [
                    at(
                        'Lever module:2/(Lever housing/Housing|Insert M3 lever)',
                        [160, 0, 0]
                    )
                ],
                view: FROM_RIGHT
            },
            {
                add: [
                    at(
                        '(Screw M3x10 DIN912|Washer M3 DIN125) joint:[5-8]$',
                        RIGHT
                    )
                ],
                view: FROM_RIGHT,
                through: /Lever module:2.*Housing/
            },
            {
                add: [
                    at('Lever module:2/Lever electronics', RIGHT),
                    at('Lever module:2/Screw M2x6 DIN912 lever board', RIGHT)
                ],
                view: FROM_RIGHT
            },
            {
                add: [
                    at('Start plate/|Lever module:2/Cable buttons', FACE),
                    at('Lever module:2/Lever housing/Side cover', RIGHT),
                    at(screws('Lever module:2', '(:2)?'), [140, 0, 0]),
                    at(screws('Lever module:2', ':[34]'), DOWN),
                    at('Lever module:2/Lever housing/Rubber foot', DOWN),
                    at(lever('Lever module:2', 'Brake kit'), [0, 0, 170]),
                    at(screws('Lever module:2', ':[5-8]'), [0, 0, 210]),
                    at(screws('Lever module:2', ':(9|1[0-4])'), DOWN)
                ],
                view: FROM_RIGHT
            },
            {
                add: [at('End cheek right|Screw M3x10 DIN7991 cheek', RIGHT)],
                view: FROM_RIGHT
            }
        ]
    },
    {
        section: 'First use',
        onDesk: true,
        steps: [{ view: FROM_REAR }, {}, {}, {}]
    }
]

/** Parts on the scene at a step: those that stand already, and those that come in with their way. */
export function scene(nodes: string[], chapter: number, step: number) {
    const standing = new Set<string>()
    const coming = new Map<string, Way>()
    let first = chapter
    while (CHAPTERS[first].onDesk) first--
    for (let c = first; c <= chapter; c++) {
        const { base, steps } = CHAPTERS[c]
        if (base) for (const n of nodes) if (base.test(n)) standing.add(n)
        for (let s = 0; s < (c === chapter ? step : steps.length); s++)
            for (const move of steps[s].add ?? [])
                for (const n of nodes) if (move.parts.test(n)) standing.add(n)
    }
    const { add = [], bench } = CHAPTERS[chapter].steps[step]
    // What is made on the bench stands alone, unless something is added to the work at the same time.
    if (bench && !add.length) standing.clear()
    for (const move of [...add, ...(bench ?? [])])
        for (const n of nodes)
            if (move.parts.test(n) && !standing.has(n) && !coming.has(n))
                coming.set(n, move.from)
    return { standing, coming }
}
