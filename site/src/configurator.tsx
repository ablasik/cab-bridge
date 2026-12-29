import { lazy, useMemo, useState } from 'react'
import type { Options } from './bom'
import { GROUPS, STANDARD, VAT, cost, csv } from './bom'
import { SEEN, USD, file, pln, printing, rows } from './data'
import { useRemembered } from './use-remembered'

const Scene = lazy(() => import('./scene'))

// The drive levers whose plate is drawn, see docs/6-design.mdx.
const PLATES = [
    {
        id: 'N1',
        name: 'Impuls',
        feel: 'S1',
        note: 'Emergency brake at the end of the travel.'
    },
    {
        id: 'N2',
        name: 'Dragon 2',
        feel: 'S6',
        note: 'No emergency brake on this lever, the brake lever has it.'
    },
    { id: 'N3', name: 'Pendolino ED250', feel: 'S7', note: '' },
    {
        id: 'N4',
        name: 'Elf EN76, EN96',
        feel: 'S8',
        note: 'Emergency brake at the end of the travel.'
    },
    { id: 'N5', name: 'Traxx E186', feel: 'S5', note: '' }
]

type Saved = {
    options: Options
    plate: string
    have: Record<string, boolean>
    prices: Record<string, number>
    vat: boolean
    shipping: number
    usd: number
}
const FIRST: Saved = {
    options: STANDARD,
    plate: 'N1',
    have: {},
    prices: {},
    vat: true,
    shipping: 0,
    usd: USD.rate
}

function Choice<Value extends string | boolean>({
    title,
    value,
    options,
    onChange
}: {
    title: string
    value: Value
    options: [Value, string, string?][]
    onChange: (value: Value) => void
}) {
    return (
        <fieldset>
            <legend>{title}</legend>
            {options.map(([v, name, note]) => (
                <label key={String(v)} className="choice">
                    <input
                        type="radio"
                        name={title}
                        checked={value === v}
                        onChange={() => onChange(v)}
                    />
                    <span>
                        {name}
                        {note && <small>{note}</small>}
                    </span>
                </label>
            ))}
        </fieldset>
    )
}

export function ConfiguratorPage() {
    const [saved, save] = useRemembered<Saved>('desk', FIRST)
    const { options, plate, usd } = saved
    const [copied, setCopied] = useState(false)
    const set = (part: Partial<Saved>) => save({ ...saved, ...part })
    const option = (part: Partial<Options>) =>
        set({ options: { ...options, ...part } })
    const list = useMemo(() => rows(usd, options), [usd, options])
    const { total, groups, open } = cost(list, saved)
    const { grams, minutes } = printing(options)
    const chosen = PLATES.find((p) => p.id === plate) ?? PLATES[0]
    const highest = Math.max(...Object.values(groups), 1)

    const download = () => {
        const link = document.createElement('a')
        // The mark at the start tells Excel that the file is UTF-8.
        link.href = URL.createObjectURL(
            new Blob(['\ufeff', csv(list, saved)], { type: 'text/csv' })
        )
        link.download = 'dragonbridge-parts.csv'
        link.click()
        URL.revokeObjectURL(link.href)
    }
    const copy = async () => {
        await navigator.clipboard.writeText(csv(list, saved))
        setCopied(true)
        setTimeout(() => setCopied(false), 2000)
    }

    return (
        <main className="config">
            <header className="band">
                <h1>Your desk and what it costs</h1>
                <p>
                    Two lever modules with the control module between them.
                    Choose, and the parts list follows.
                </p>
            </header>
            <div className="bench">
                <section className="stage" aria-label="Preview">
                    <Scene
                        whole
                        label={`Desk with the drive lever of the ${chosen.name}`}
                        turn={`${plate}/${options.ballast}`}
                        through={
                            options.ballast ? /Control housing/ : undefined
                        }
                        show={(nodes) => ({
                            standing: new Set(
                                nodes.filter((n) => {
                                    const spare = /Panel N([1-5]) /.exec(n)
                                    if (spare) return `N${spare[1]}` === plate
                                    return (
                                        options.ballast ||
                                        !n.includes('Ballast')
                                    )
                                })
                            ),
                            coming: new Map()
                        })}
                    />
                </section>
                <form onSubmit={(e) => e.preventDefault()}>
                    <Choice
                        title="Drive lever"
                        value={plate}
                        onChange={(v) => set({ plate: v })}
                        options={PLATES.map((p) => [
                            p.id,
                            p.name,
                            `Plate ${p.id}, feel ${p.feel}`
                        ])}
                    />
                    <p className="note">
                        {chosen.note} The feel comes from the motor, so it can
                        be changed later in the settings.
                        {plate !== 'N1' && (
                            <>
                                {' '}
                                <strong>
                                    There is no print file for plate {plate}{' '}
                                    yet.
                                </strong>{' '}
                                It is drawn in{' '}
                                <a
                                    href={file(
                                        'hardware/platform/dragonbridge-desk-public.sc'
                                    )}
                                >
                                    the model of the desk
                                </a>
                                .
                            </>
                        )}
                    </p>
                    <Choice
                        title="Connection to the computer"
                        value={options.wifi}
                        onChange={(wifi) => option({ wifi })}
                        options={[
                            [true, 'USB and Wi-Fi', 'Pico 2 W'],
                            [false, 'USB only', 'Pico 2']
                        ]}
                    />
                    <Choice
                        title="Cables"
                        value={options.cables}
                        onChange={(cables) => option({ cables })}
                        options={[
                            ['made', 'Made to order', 'No crimping'],
                            [
                                'own',
                                'Crimp them yourself',
                                'Needs the tool for JST PH and XH'
                            ]
                        ]}
                    />
                    <Choice
                        title="Weight inside the control module"
                        value={options.ballast}
                        onChange={(ballast) => option({ ballast })}
                        options={[
                            [false, 'None'],
                            [
                                true,
                                'Ballast box',
                                'Only if the desk slides on your table'
                            ]
                        ]}
                    />
                    <label className="field">
                        Number of desks
                        <input
                            type="number"
                            min={1}
                            max={20}
                            value={options.desks}
                            onChange={(e) =>
                                option({
                                    desks: Math.min(
                                        20,
                                        Math.max(
                                            1,
                                            Math.round(+e.target.value) || 1
                                        )
                                    )
                                })
                            }
                        />
                    </label>
                </form>
            </div>

            <section className="costs">
                <div className="sum">
                    <p>
                        {open.length ? 'So far' : 'Together'}
                        {saved.vat ? ', with VAT' : ', without VAT'}
                    </p>
                    <strong className="total">{pln(total)}</strong>
                    {open.length > 0 && (
                        <p className="warn">
                            {open.length}{' '}
                            {open.length === 1 ? 'part has' : 'parts have'} no
                            price yet and {open.length === 1 ? 'is' : 'are'} not
                            in this sum. Type the prices you find into the list
                            below.
                        </p>
                    )}
                </div>
                <div className="bars">
                    {GROUPS.map((g) => (
                        <div key={g}>
                            <span>{g}</span>
                            <i
                                style={{
                                    width: `${((groups[g] ?? 0) / highest) * 100}%`
                                }}
                            />
                            <b>{pln(groups[g] ?? 0)}</b>
                        </div>
                    ))}
                </div>
                <div className="fields">
                    <label className="field">
                        Dollar in PLN
                        <input
                            type="number"
                            step="0.01"
                            min="0"
                            value={usd}
                            onChange={(e) => set({ usd: +e.target.value })}
                        />
                    </label>
                    <label className="field">
                        Shipping of all other shops, PLN
                        <input
                            type="number"
                            min="0"
                            value={saved.shipping}
                            onChange={(e) =>
                                set({ shipping: +e.target.value || 0 })
                            }
                        />
                    </label>
                    <label className="tick">
                        <input
                            type="checkbox"
                            checked={saved.vat}
                            onChange={(e) => set({ vat: e.target.checked })}
                        />
                        Add {VAT * 100} % VAT
                    </label>
                </div>
                <p className="note">
                    Prices of the shops were last looked up on {SEEN}, the
                    boards on 2026-12-28. Dollar: average rate of the National
                    Bank of Poland of {USD.date}. The smallest order of boards
                    is enough for two desks. Printing takes{' '}
                    {Math.round(minutes / 60)} hours and{' '}
                    {Object.entries(grams)
                        .map(([m, g]) => `${(g / 1000).toFixed(2)} kg of ${m}`)
                        .join('; ')}
                    , without supports.
                </p>
            </section>

            <section className="list">
                <div className="head">
                    <h2>Parts list</h2>
                    <button onClick={copy}>{copied ? 'Copied' : 'Copy'}</button>
                    <button onClick={download}>Download CSV</button>
                    <button onClick={() => save(FIRST)}>Start over</button>
                </div>
                <table>
                    <thead>
                        <tr>
                            <th>At home</th>
                            <th>Part</th>
                            <th>Buy</th>
                            <th>Shop</th>
                            <th>PLN net each</th>
                            <th>PLN net</th>
                        </tr>
                    </thead>
                    {GROUPS.map((g) => (
                        <tbody key={g}>
                            <tr className="group">
                                <th colSpan={6} scope="rowgroup">
                                    {g}
                                </th>
                            </tr>
                            {list
                                .filter((r) => r.group === g)
                                .map((r) => {
                                    const price = saved.prices[r.id] ?? r.price
                                    return (
                                        <tr
                                            key={r.id}
                                            className={
                                                saved.have[r.id]
                                                    ? 'have'
                                                    : price === null
                                                      ? 'open'
                                                      : ''
                                            }
                                        >
                                            <td data-l="At home">
                                                <input
                                                    type="checkbox"
                                                    aria-label={`I have: ${r.part}`}
                                                    checked={!!saved.have[r.id]}
                                                    onChange={(e) =>
                                                        set({
                                                            have: {
                                                                ...saved.have,
                                                                [r.id]:
                                                                    e.target
                                                                        .checked
                                                            }
                                                        })
                                                    }
                                                />
                                            </td>
                                            <td data-l="Part">
                                                {r.part}
                                                <small>{r.order}</small>
                                            </td>
                                            <td data-l="Buy">
                                                {r.buy} {r.unit}
                                                {r.buy > r.need && (
                                                    <small>
                                                        needs {r.need}
                                                    </small>
                                                )}
                                            </td>
                                            <td data-l="Shop">
                                                {r.shop || 'any'}
                                            </td>
                                            <td data-l="PLN net each">
                                                {r.price === null ? (
                                                    <input
                                                        type="number"
                                                        min="0"
                                                        step="0.01"
                                                        placeholder="price"
                                                        aria-label={`Price of ${r.part}`}
                                                        value={
                                                            saved.prices[
                                                                r.id
                                                            ] ?? ''
                                                        }
                                                        onChange={(e) => {
                                                            const prices = {
                                                                ...saved.prices
                                                            }
                                                            if (
                                                                e.target
                                                                    .value ===
                                                                ''
                                                            )
                                                                delete prices[
                                                                    r.id
                                                                ]
                                                            else
                                                                prices[r.id] =
                                                                    +e.target
                                                                        .value
                                                            set({ prices })
                                                        }}
                                                    />
                                                ) : (
                                                    r.price.toFixed(2)
                                                )}
                                            </td>
                                            <td data-l="PLN net">
                                                {price === null
                                                    ? 'open'
                                                    : (price * r.buy).toFixed(
                                                          2
                                                      )}
                                            </td>
                                        </tr>
                                    )
                                })}
                        </tbody>
                    ))}
                </table>
            </section>
        </main>
    )
}
