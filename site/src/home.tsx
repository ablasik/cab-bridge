import hero from '../../src/assets/desk/hero.webp'
import { STANDARD, cost } from './bom'
import { CHAPTERS } from './steps'
import { GITHUB, USD, figure, pln, printing, rows, safety } from './data'
import { Text } from './text'

const list = rows(USD.rate, STANDARD)
const { total } = cost(list, { have: {}, prices: {}, vat: true, shipping: 0 })
const hours = Math.round(printing(STANDARD).minutes / 60)
const steps = CHAPTERS.reduce((n, c) => n + c.steps.length, 0)

const FACTS = [
    'Width × depth × height',
    'Weight',
    'Force at the grip',
    'Feel',
    'Buttons',
    'Knobs',
    'Display',
    'Input'
]

export function HomePage() {
    return (
        <main>
            <section className="hero">
                <div>
                    <h1>Drive SimRail with real levers, buttons and lamps</h1>
                    <p>
                        DragonBridge is an open control desk you print and build
                        yourself. The game gets the position of the lever, the
                        desk gets the lamps and pressures of the train back.
                    </p>
                    <p className="links">
                        <a className="main" href="#/guide">
                            See how it is built
                        </a>
                        <a href="#/configure">Choose yours and its cost</a>
                    </p>
                </div>
                <img
                    src={hero}
                    alt="Blue control desk with a T-shaped drive lever, a display, twelve buttons and a brake lever with a ball grip"
                    width={1500}
                    height={1050}
                />
            </section>
            <section className="status">
                <h2>Nobody has built this desk yet</h2>
                <p>
                    It is checked on the computer only. Print the test pieces
                    and one lever before you order boards and parts for the
                    whole desk.{' '}
                    <a href="#/documents/1-desk/not-tested-yet">
                        What is not tested
                    </a>
                </p>
            </section>
            <section className="band three">
                <div>
                    <strong>{steps}</strong>
                    <h3>steps in 3D</h3>
                    <p>
                        Every part flies to its place. Turn the desk, look
                        inside, tick off what is done.
                    </p>
                    <a href="#/guide">Open the guide</a>
                </div>
                <div>
                    <strong>{pln(Math.round(total)).replace('.00', '')}</strong>
                    <h3>for the parts priced so far</h3>
                    <p>
                        With VAT, without shipping and the parts that have no
                        price yet. The list says which.
                    </p>
                    <a href="#/configure">Open the parts list</a>
                </div>
                <div>
                    <strong>{hours} h</strong>
                    <h3>of printing</h3>
                    <p>
                        On a printer with a bed of 256 mm. The files are STEP,
                        turned as they lie on the bed.
                    </p>
                    <a href={`${GITHUB}/tree/master/hardware/platform/print`}>
                        Open the print files
                    </a>
                </div>
            </section>
            <section className="band facts">
                <h2>The desk in figures</h2>
                <dl>
                    {FACTS.map((k) => (
                        <div key={k}>
                            <dt>{k}</dt>
                            <dd>{figure(k)}</dd>
                        </div>
                    ))}
                </dl>
            </section>
            <section className="band safety">
                <h2>Safety</h2>
                <ul>
                    {safety.map((line) => (
                        <li key={line}>
                            <Text>{line}</Text>
                        </li>
                    ))}
                </ul>
            </section>
        </main>
    )
}
