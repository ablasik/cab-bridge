// The parts list of a chosen desk with its cost. Counts come from docs/tables.json, which docs.py writes from the boards
// and the model, prices from parts.json. Nothing is counted a second time here.
import type { Tables } from './markdown.ts'
import { plain, table } from './markdown.ts'

export type Options = {
    desks: number
    cables: 'made' | 'own'
    ballast: boolean
    wifi: boolean
}
export const STANDARD: Options = {
    desks: 1,
    cables: 'made',
    ballast: false,
    wifi: true
}

export type Row = {
    id: string
    group: Group
    part: string
    order: string
    shop: string
    /** Needed for the desks. */
    need: number
    /** Bought: whole packs. */
    buy: number
    unit: string
    /** PLN net for one, null: nobody looked it up yet. */
    price: number | null
}
export const GROUPS = [
    'Circuit boards',
    'Electronics to solder and plug in',
    'Mechanical parts',
    'Printing',
    'Cables and small materials'
] as const
export type Group = (typeof GROUPS)[number]

type Price = [string, string, number | null, number]
export type Parts = {
    seen: string
    mech: Record<string, Price>
    small: [string, string, string, number | null, string][]
    offer: {
        date: string
        dhl: number
        boards: Record<string, [string, number, number, number]>
    }
}
export type Slices = Record<string, { part: string; g: number; min: number }>

/** Offer of JLCPCB for the boards of two desks, in USD. */
export const quote = ({ offer }: Parts) =>
    Object.values(offer.boards).reduce(
        (sum, [, , bare, fitting]) => sum + bare + fitting,
        0
    )

const pieces = (file: string) => Number(/-x(\d+)$/.exec(file)?.[1] ?? 1)
const used = (slices: Slices, ballast: boolean) =>
    Object.entries(slices).filter(
        ([f]) =>
            !f.startsWith('test-') && (ballast || !f.startsWith('optional-'))
    )
const material = (part: string) =>
    part.startsWith('Frame')
        ? 'ASA, black'
        : /^(Housing|Side cover|Control top|Panel)/.test(part)
          ? 'PETG-CF, Dusk Blue'
          : 'PETG, black'

/** Weight and time of all prints. */
export function printing(slices: Slices, o: Options) {
    const grams: Record<string, number> = {}
    let minutes = 0
    for (const [file, s] of used(slices, o.ballast)) {
        const n = pieces(file) * o.desks
        const m = material(s.part)
        grams[m] = (grams[m] ?? 0) + n * s.g
        minutes += n * s.min
    }
    return { grams, minutes }
}

// What one order needs once, however many desks: a tool, a roll or a bottle.
const ONCE =
    /^(Thread locker|Foam sheet|Closed-cell foam|Cable ties Hell|Grease|Wire 26|Nozzle|Solder|Filament PETG, a little)/
const OWN_CABLES = /^(PH|XH) housing|^Crimp contact|^Ribbon socket/

export function rows(
    tables: Tables,
    parts: Parts,
    slices: Slices,
    usd: number,
    o: Options
): Row[] {
    const out: Row[] = []
    const add = (row: Omit<Row, 'id' | 'unit'> & { unit?: string }) =>
        out.push({
            unit: '',
            ...row,
            id: `${row.group}: ${row.part}, ${row.order}`
        })
    const { offer } = parts
    // Five boards of each kind and parts on two of them: the smallest order is enough for two desks.
    const orders = Math.ceil(o.desks / 2)
    add({
        group: 'Circuit boards',
        part: 'All five boards with their parts, made for two desks',
        order: `gerber/ and assembly/, offer of ${offer.date}`,
        shop: 'JLCPCB',
        need: orders,
        buy: orders,
        unit: orders > 1 ? 'orders' : 'order',
        price: quote(parts) * usd
    })
    add({
        group: 'Circuit boards',
        part: 'Delivery of the boards, DHL Express',
        order: '',
        shop: 'JLCPCB',
        need: orders,
        buy: orders,
        price: offer.dhl * usd
    })
    for (const [part, order, , , desk, , fitted, shop, listed] of table(
        tables,
        'electronics'
    )) {
        // The motor chip is not in the offer: JLCPCB had none.
        const chip = order.startsWith('Analog Devices TMC9660')
        if (/^C\d/.test(fitted) && !chip) continue
        const cable = OWN_CABLES.test(part)
        if (cable && o.cables === 'made') continue
        const need = Number(desk) * o.desks
        add({
            group: cable
                ? 'Cables and small materials'
                : 'Electronics to solder and plug in',
            part,
            order: chip ? 'TMC9660ATB+ (DigiKey), not in the offer' : order,
            shop: chip ? 'DigiKey' : shop,
            need,
            buy: need,
            price: listed && Number(listed) ? Number(listed) : null
        })
    }
    for (const [part, desk, , order, shop] of table(tables, 'model')) {
        const [, , price, pack] = parts.mech[part] ?? ['', '', null, 1]
        // The ballast box takes eight screws and eight inserts, the table counts them.
        const spare =
            !o.ballast && /^(M3×10 DIN 7991|Heat-set insert M3)/.test(part)
                ? 8
                : 0
        const need = (Number(desk) - spare) * o.desks
        const buy = Math.max(need, pack)
        add({
            group: 'Mechanical parts',
            part,
            order,
            shop,
            need,
            buy,
            price
        })
    }
    const { grams } = printing(slices, o)
    for (const [text, amount, shop, price, use] of parts.small) {
        if (text.startsWith('Finished cables') && o.cables !== 'made') continue
        if (text.startsWith('Wire 26') && o.cables !== 'own') continue
        if (text.startsWith('Steel balls') && !o.ballast) continue
        const roll = /^Filament .*(PETG-CF|PETG, black|ASA, black)/.exec(text)
        const [, n, unit] = /^(\d+)\s*(.*)$/.exec(amount) ?? ['', '1', '']
        const kilos = roll
            ? Object.entries(grams).find(([m]) => m.startsWith(roll[1]))?.[1]
            : undefined
        // A tenth more for brims, supports and a failed print.
        const need =
            kilos !== undefined
                ? Math.ceil((kilos * 1.1) / 1000)
                : Number(n) * (ONCE.test(text) ? 1 : o.desks)
        const pico = text.startsWith('Raspberry Pi Pico')
        const [name, ...rest] = plain(text).split(', ')
        add({
            group: /^(Filament|Nozzle)/.test(text)
                ? 'Printing'
                : 'Cables and small materials',
            part: pico
                ? `Raspberry Pi Pico 2${o.wifi ? ' W' : ''} with headers`
                : /^Filament|^Cable ties/.test(text)
                  ? plain(text).replace(/, 1 kg/, '')
                  : name,
            order:
                pico || /^Filament|^Cable ties/.test(text)
                    ? use
                    : rest.join(', ') || use,
            shop: price === null && shop !== 'at hand' ? '' : shop,
            need,
            buy: need,
            unit: kilos !== undefined ? 'kg' : unit === 'each' ? '' : unit,
            price: shop === 'at hand' ? 0 : price
        })
    }
    return out
}

export type Choices = {
    /** Rows somebody has at home already. */
    have: Record<string, boolean>
    /** Prices typed in, PLN net for one. */
    prices: Record<string, number>
    vat: boolean
    shipping: number
}

export const VAT = 0.23

export function cost(list: Row[], c: Choices) {
    let net = 0
    const open: Row[] = []
    const groups: Partial<Record<Group, number>> = {}
    for (const row of list) {
        if (c.have[row.id]) continue
        const price = c.prices[row.id] ?? row.price
        if (price === null) {
            open.push(row)
            continue
        }
        const sum = price * row.buy
        net += sum
        groups[row.group] = (groups[row.group] ?? 0) + sum
    }
    const factor = c.vat ? 1 + VAT : 1
    for (const g of GROUPS) if (groups[g]) groups[g]! *= factor
    return { total: net * factor + c.shipping, groups, open }
}

/** For a spreadsheet: semicolons and decimal commas open right away in a Polish Excel, a point in any other. */
export function csv(list: Row[], c: Choices) {
    const cell = (v: string | number) => `"${String(v).replace(/"/g, '""')}"`
    const lines = list.map((r) => {
        const price = c.prices[r.id] ?? r.price
        return [
            r.group,
            r.part,
            r.order,
            r.shop,
            r.need,
            r.buy,
            r.unit,
            price === null ? '' : price.toFixed(4),
            price === null ? '' : (price * r.buy).toFixed(2),
            c.have[r.id] ? 'yes' : ''
        ]
            .map(cell)
            .join(',')
    })
    return [
        'Group,Part,Order number,Shop,Needed,To buy,Unit,PLN net each,PLN net,At home',
        ...lines
    ].join('\r\n')
}
