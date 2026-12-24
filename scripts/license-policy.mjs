// Which licences may ship without a decision by the owner.
const ALLOWED = new Set([
    '0BSD',
    'Apache-2.0',
    'BlueOak-1.0.0',
    'BSD-2-Clause',
    'BSD-3-Clause',
    'BSL-1.0',
    'CC0-1.0',
    'ISC',
    'MIT',
    'MIT-0',
    'Unicode-3.0',
    'Unlicense',
    'Zlib'
])
const COPYLEFT = /GPL|MPL|EPL|CDDL|EUPL|OSL|CC-BY-SA|SSPL|CPL|Sleepycat/

const RANK = { ok: 0, copyleft: 1, unknown: 2 }

/** Crates and some packages still write "MIT/Apache-2.0" or "Apache-2.0 / MIT". */
export const normalize = (expr) =>
    expr
        .replace(/\s*\/\s*/g, ' OR ')
        .replace(/\s+/g, ' ')
        .trim()

/**
 * `ok`: the terms allow the package as it is. `copyleft`: needs a decision.
 * `unknown`: no SPDX id we know. OR picks the best term, AND needs all.
 */
export function judge(expr) {
    const tokens = normalize(expr).match(/\(|\)|[^\s()]+/g) ?? []
    let at = 0
    const atom = () => {
        const token = tokens[at++]
        if (token === '(') {
            const inner = or()
            if (tokens[at++] !== ')') return 'unknown'
            return inner
        }
        if (!token || token === 'AND' || token === 'OR') return 'unknown'
        if (tokens[at] === 'WITH') {
            at += 2
            return 'unknown'
        }
        if (ALLOWED.has(token)) return 'ok'
        return COPYLEFT.test(token) ? 'copyleft' : 'unknown'
    }
    const and = () => {
        let worst = atom()
        while (tokens[at] === 'AND') {
            at++
            const next = atom()
            if (RANK[next] > RANK[worst]) worst = next
        }
        return worst
    }
    const or = () => {
        let best = and()
        while (tokens[at] === 'OR') {
            at++
            const next = and()
            if (RANK[next] < RANK[best]) best = next
        }
        return best
    }
    const result = or()
    return at === tokens.length ? result : 'unknown'
}
