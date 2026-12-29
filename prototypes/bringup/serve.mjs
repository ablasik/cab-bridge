// Looks at the diagnosis page without a board: node prototypes/bringup/serve.mjs [--cost]
// Then open http://localhost:8123/?scene=fresh&tab=4 with the scene fresh, good, faults or panel.
import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '../..')
const binary = path.join(root, 'build', 'bringup-harness')
mkdirSync(path.dirname(binary), { recursive: true })
execFileSync(
    process.env.CXX ?? 'c++',
    // prettier-ignore
    ['-std=c++17', '-O2', '-o', binary, path.join(import.meta.dirname, 'harness.cpp')],
    { stdio: 'inherit' }
)
const html = (...args) => execFileSync(binary, args.map(String))

if (process.argv.includes('--cost')) {
    for (const part of ['all', 'live', 'diagnosis'])
        for (const scene of ['good', 'fresh', 'faults'])
            process.stdout.write(html(scene, part, 0, 4, -1, 'cost'))
    process.exit()
}

const htmx = readFileSync(
    path.join(root, 'src-firmware/firmware/htmx.js.h'),
    'utf8'
)
const script = htmx.slice(htmx.indexOf('R"JS(') + 5, htmx.lastIndexOf(')JS"'))

const styles = ['web_art.h', 'desk.css.h']
    .map((file) => {
        const source = readFileSync(
            path.join(root, 'src-firmware/firmware', file),
            'utf8'
        )
        return source.slice(source.indexOf('(') + 1, source.lastIndexOf(')'))
    })
    .join('\n')

let scene = 'fresh'
let lamp = -1
createServer(async (request, response) => {
    const url = new URL(request.url, 'http://localhost')
    let body = ''
    for await (const chunk of request) body += chunk
    const form = new URLSearchParams(body || url.search)
    const language = form.get('language') ?? 0
    const send = (text, type = 'text/html; charset=utf-8') => {
        response.setHeader('Content-Type', type)
        response.end(text)
    }
    if (url.pathname === '/desk.css')
        return send(styles, 'text/css; charset=utf-8')
    if (url.pathname.startsWith('/htmx')) return send(script, 'text/javascript')
    if (url.pathname === '/lamps') {
        lamp = form.get('only') ?? -1
        return send('')
    }
    if (request.method === 'POST') return send('')
    if (url.pathname === '/') scene = url.searchParams.get('scene') ?? scene
    const part =
        { '/diagnosis': 'diagnosis', '/live': 'live' }[url.pathname] ?? 'all'
    send(html(scene, part, language, form.get('tab') ?? 0, lamp))
}).listen(8123, '127.0.0.1', () => console.log('http://localhost:8123/?tab=4'))
