import desk from '../../docs/1-desk.mdx?raw'
import build from '../../docs/2-build.mdx?raw'
import json from '../../docs/tables.json'
import slices from '../../hardware/platform/cad/slice.json'
import parts from '../../hardware/platform/parts.json'
import type { Options, Parts, Slices } from './bom'
import { printing as print, rows as list } from './bom'
import type { Tables } from './markdown'
import { plain, sections } from './markdown'

export const GITHUB = 'https://github.com/ablasik/dragon-bridge'
export const file = (path: string) => `${GITHUB}/blob/master/${path}`
/** Average rate of the National Bank of Poland, table 250/A/NBP/2026. The reader can type another one. */
export const USD = { rate: 4.1433, date: '2026-12-28' }
export const SEEN = parts.seen
export const tables = json as unknown as Tables
export const guide = sections(build)
export const safety = sections(desk).find((s) => s.title === 'Safety')!.intro
/** A value out of the tables "In figures". */
export function figure(name: string) {
    const row = desk.split('\n').find((l) => l.startsWith(`| ${name} `))
    if (!row) throw Error(`no figure "${name}"`)
    return plain(row.split('|')[2].trim())
}
export const rows = (usd: number, o: Options) =>
    list(tables, parts as unknown as Parts, slices as Slices, usd, o)
export const printing = (o: Options) => print(slices as Slices, o)
export const pln = (n: number) =>
    `${n.toLocaleString('en-GB', { minimumFractionDigits: 2, maximumFractionDigits: 2 })} PLN`
