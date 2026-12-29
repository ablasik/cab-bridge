import parts from '../../hardware/platform/parts.json'

const BOUGHT = (parts.bodies as [string, string][]).map(
    ([key, name]) => [new RegExp(`^(${key.trim()})`), name] as const
)
const OWN: [RegExp, string][] = [
    [/Main board$/, 'Board main'],
    [/Pico 2 W$/, 'Raspberry Pi Pico 2 W'],
    [/Panel board$/, 'Board panel'],
    [/Knob board$/, 'Board knobs'],
    [/Lever board$/, 'Board lever'],
    [/Direction board$/, 'Board lid'],
    [/Motor 17HS/, 'Motor with encoder 17HS15-1504-ME1K'],
    [/Motor shaft$/, 'Motor shaft'],
    [/legend/i, 'Letters'],
    [/GQ16 (body|ring)$/, 'Button ONPOW GQ16, 16 mm'],
    [/GQ16 nut$/, 'Nut of a button'],
    [/LCD/, 'Display Waveshare 29318, 3.5 inch'],
    [/Encoder .*(nut|washer)$/, 'Nut and washer of an encoder'],
    [/Encoder/, 'Encoder Bourns PEC11R'],
    [/Ribbon display/, 'Ribbon cable to display and knobs'],
    [/Ribbon (left|right)/, 'Ribbon cable to a lever module'],
    [/Control housing$/, 'Control housing'],
    [/Ballast box, only if needed$/, 'Ballast box']
]

/** What a part of the 3D model is called in the parts list. */
export function nameOf(node: string) {
    const own = OWN.find(([key]) => key.test(node))
    if (own) return own[1]
    const pieces = node.split('/')
    for (const piece of [...pieces].reverse()) {
        const bought = BOUGHT.find(([key]) => key.test(piece))
        if (bought) return bought[1]
    }
    return pieces[pieces.length - 1].replace(/:\d+$/, '')
}

/** New parts of a step with their number, in the order of the list. */
export function counted(nodes: Iterable<string>, copies: Map<string, number>) {
    const n = new Map<string, number>()
    for (const node of nodes) {
        // Counted by their body, not by ring, glass or pins.
        if (/legend|GQ16 ring$|LCD (?!3\.5 PCB)|Motor shaft$/i.test(node))
            continue
        const name = nameOf(node)
        n.set(name, (n.get(name) ?? 0) + (copies.get(node) ?? 1))
    }
    return [...n]
}
