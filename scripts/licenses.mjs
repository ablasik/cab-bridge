// Collects the licence notices of everything an installer or a firmware image contains
// into src/assets/licenses.json, which the About dialog shows. Fails on a licence that
// is unknown or copyleft and has no decision in scripts/license-decisions.json.
//   pnpm run licenses
// Needs the cargo crates (cargo fetch) and the Arduino libraries (pnpm build:firmware once).
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import {
    existsSync,
    readdirSync,
    readFileSync,
    realpathSync,
    writeFileSync
} from 'node:fs'
import { homedir } from 'node:os'
import path from 'node:path'
import { build } from 'vite'
import { inputsHash } from './license-inputs.mjs'
import { judge, normalize } from './license-policy.mjs'

const root = path.resolve(import.meta.dirname, '..')
const decisions = JSON.parse(
    readFileSync(path.join(root, 'scripts/license-decisions.json'), 'utf8')
)
// Texts the packages do not ship, fetched from the official repositories (see notices/sources.json).
const sources = JSON.parse(
    readFileSync(path.join(root, 'scripts/notices/sources.json'), 'utf8')
)
const entries = []
const problems = []

const LICENSE_FILE = /^(licen[cs]e|copying|notice|unlicense)/i
const read = (file) => readFileSync(file, 'utf8').replace(/\r\n/g, '\n').trim()

/** Licence files at the top of a package folder. */
function licenseTexts(dir) {
    return readdirSync(dir, { withFileTypes: true })
        .filter((f) => f.isFile() && LICENSE_FILE.test(f.name))
        .sort((a, b) => a.name.localeCompare(b.name))
        .map((f) => read(path.join(dir, f.name)))
}

/** The licence comment at the top of a source file, without the comment marks. */
function headerComment(file) {
    const m = /\/\*([\s\S]*?)\*\//.exec(read(file))
    return m[1].replace(/^[ \t]*\* ?/gm, '').trim()
}

function add(kind, name, version, license, texts, extra = {}) {
    const id = `${kind}:${name}`
    const fetched = sources[id]
    if (fetched)
        texts = fetched.files.map((f) =>
            read(path.join(root, 'scripts/notices', f))
        )
    const license_ = normalize(license)
    const verdict = judge(license_)
    const decision = decisions[id]
    if (verdict !== 'ok' && !decision)
        problems.push(`${id}@${version}: ${license_} (${verdict})`)
    if (!texts.length && !decision?.noText && !extra.manualText)
        problems.push(`${id}@${version}: no licence text found`)
    entries.push({
        kind,
        name,
        version,
        license: license_,
        texts,
        ...(decision ? { decision: decision.reason } : {}),
        ...(fetched ? { sources: fetched.urls } : {}),
        ...(fetched?.note || extra.note
            ? { note: fetched?.note ?? extra.note }
            : {})
    })
}

// ── npm: the modules vite put into the bundle ───────────────────────────
const result = await build({
    root,
    logLevel: 'silent',
    build: { write: false }
})
const bundles = [result].flat().flatMap((r) => r.output ?? [])
const dirs = new Set()
for (const out of bundles)
    for (const id of Object.keys(out.modules ?? {})) {
        const at = id.lastIndexOf('/node_modules/')
        if (at < 0) continue
        const [first, second] = id.slice(at + 14).split('/')
        dirs.add(
            id.slice(0, at + 14) +
                (first.startsWith('@') ? `${first}/${second}` : first)
        )
    }
// Style packages are imported by the CSS, not by a module.
for (const name of ['tailwindcss', 'tw-animate-css'])
    dirs.add(realpathSync(path.join(root, 'node_modules', name)))
for (const dir of [...dirs].sort()) {
    const pkg = JSON.parse(readFileSync(path.join(dir, 'package.json'), 'utf8'))
    add(
        'npm',
        pkg.name,
        pkg.version,
        pkg.license ?? pkg.licenses?.map((l) => l.type).join(' OR ') ?? '',
        licenseTexts(dir)
    )
}

// ── Rust: normal dependencies of the app on the three desktop systems ───
const crates = new Map()
for (const target of [
    'x86_64-pc-windows-msvc',
    'aarch64-apple-darwin',
    'x86_64-unknown-linux-gnu'
]) {
    const meta = JSON.parse(
        execFileSync(
            'cargo',
            [
                'metadata',
                '--locked',
                '--format-version',
                '1',
                '--filter-platform',
                target
            ],
            {
                cwd: path.join(root, 'src-tauri'),
                maxBuffer: 1 << 28,
                encoding: 'utf8'
            }
        )
    )
    const packages = new Map(meta.packages.map((p) => [p.id, p]))
    const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]))
    const seen = new Set()
    const walk = (id) => {
        if (seen.has(id)) return
        seen.add(id)
        for (const dep of nodes.get(id).deps)
            // A null kind is a normal dependency. Build scripts and tests do not ship.
            if (dep.dep_kinds.some((k) => k.kind === null)) walk(dep.pkg)
    }
    walk(meta.resolve.root)
    for (const id of seen) {
        const p = packages.get(id)
        if (id !== meta.resolve.root) crates.set(`${p.name}@${p.version}`, p)
    }
}
const noFile = []
for (const [, p] of [...crates].sort(([a], [b]) => a.localeCompare(b))) {
    let texts = licenseTexts(path.dirname(p.manifest_path))
    if (!texts.length && !sources[`crate:${p.name}`]) {
        // Published without its licence file: the notice names the holders and where the text is.
        noFile.push(`${p.name}@${p.version}`)
        texts = [
            `${p.license}\n\nAuthors: ${p.authors.join(', ') || 'see the repository'}\nThe published crate has no licence file. Text: ${p.repository ?? 'https://crates.io/crates/' + p.name}`
        ]
    }
    add('crate', p.name, p.version, p.license ?? '', texts)
}

// Linked into the executable besides the crates.
const rustDocs = path.join(
    execFileSync('rustc', ['--print', 'sysroot'], { encoding: 'utf8' }).trim(),
    'share/doc/rust'
)
const rustText = (f) => read(path.join(rustDocs, f))
add(
    'crate',
    'Rust standard library',
    execFileSync('rustc', ['--version'], { encoding: 'utf8' }).split(' ')[1],
    'MIT OR Apache-2.0',
    [rustText('licenses/MIT.txt'), rustText('licenses/Apache-2.0.txt')]
)
// webview2-com-sys carries Microsoft's static loader (x64/WebView2LoaderStatic.lib), used on Windows.
add(
    'crate',
    'WebView2LoaderStatic.lib (Microsoft, in webview2-com-sys)',
    crates.get('webview2-com-sys@0.39.1')?.version ?? '?',
    'BSD-3-Clause',
    [],
    { manualText: true }
)

// ── Firmware: what the .uf2 image contains ──────────────────────────────
const sketch = readFileSync(
    path.join(root, 'src-firmware/firmware/sketch.yaml'),
    'utf8'
)
const arduinoData = [
    path.join(homedir(), 'Library/Arduino15'),
    path.join(homedir(), '.arduino15'),
    path.join(homedir(), 'AppData/Local/Arduino15')
].find(existsSync)
if (!arduinoData)
    problems.push('Arduino data folder not found: run pnpm build:firmware once')

// Licence of each Arduino library of sketch.yaml, read from its own file. A new library fails here.
const LIBRARIES = {
    // The ST7735 library has no licence file: its README says "MIT license, all text above must be included".
    'Adafruit ST7735 and ST7789 Library': 'MIT',
    'Adafruit GFX Library': 'BSD-2-Clause',
    'Adafruit BusIO': 'MIT'
}
for (const [, name, version] of sketch.matchAll(
    /- ([^\n(]+?) \((\d[^)]*)\)\n/g
)) {
    if (name.startsWith('platform:')) continue
    const license = LIBRARIES[name]
    if (!license) {
        problems.push(`arduino:${name}@${version}: not in LIBRARIES`)
        continue
    }
    const folder = readdirSync(path.join(arduinoData, 'internal')).find((d) =>
        d.startsWith(`${name.replace(/ /g, '_')}_${version}_`)
    )
    const dir = folder && path.join(arduinoData, 'internal', folder, name)
    add(
        'arduino',
        name,
        version,
        license,
        dir && existsSync(dir)
            ? [
                  ...licenseTexts(dir),
                  ...(name.includes('ST7735')
                      ? [read(path.join(dir, 'README.txt'))]
                      : [])
              ]
            : []
    )
}

// The core and what it links into the image (checked in the linker map of the build).
const core = sketch.match(/rp2040:rp2040 \((\d[^)]*)\)/)?.[1]
const coreDir = path.join(
    arduinoData ?? '',
    'packages/rp2040/hardware/rp2040',
    core
)
const CORE_PARTS = [
    ['arduino-pico core and its libraries', 'LGPL-2.1-or-later', 'LICENSE'],
    ['ArduinoCore-API', 'LGPL-2.1-only', 'ArduinoCore-API/LICENSE'],
    ['Raspberry Pi Pico SDK', 'BSD-3-Clause', 'pico-sdk/LICENSE.TXT'],
    ['TinyUSB', 'MIT', 'pico-sdk/lib/tinyusb/LICENSE'],
    ['lwIP', 'BSD-3-Clause', 'pico-sdk/lib/lwip/COPYING'],
    ['BearSSL', 'MIT', 'tools/libbearssl/bearssl/LICENSE.txt'],
    [
        'cyw43-driver',
        'LicenseRef-RaspberryPi-chips-only',
        'pico-sdk/lib/cyw43-driver/LICENSE.RP'
    ]
]
for (const [name, license, file] of CORE_PARTS) {
    const full = path.join(coreDir, file)
    add('firmware', name, core, license, existsSync(full) ? [read(full)] : [])
}
add(
    'firmware',
    'CYW43439 Wi-Fi radio firmware (Pico 2 W only)',
    core,
    'LicenseRef-unknown-radio-blob',
    [],
    { manualText: true }
)

// Other code in the image, seen in the linker maps of both boards (the W map adds the DHCP server).
const tinyusbNet = path.join(
    coreDir,
    'pico-sdk/lib/tinyusb/lib/networking/dhserver.c'
)
const wifiDhcp = path.join(
    coreDir,
    'libraries/WiFi/src/dhcpserver/dhcpserver.c'
)
add(
    'firmware',
    'TinyUSB dhserver.c (Sergey Fetisov, via dhcp.c)',
    core,
    'MIT',
    existsSync(tinyusbNet) ? [headerComment(tinyusbNet)] : []
)
add(
    'firmware',
    'MicroPython DHCP server (WiFi library, Pico 2 W only)',
    core,
    'MIT',
    existsSync(wifiDhcp) ? [headerComment(wifiDhcp)] : []
)
// The toolchain ships no licence files. The Rust toolchain carries the same GCC exception and GPL texts.
add(
    'firmware',
    'libgcc and libstdc++ (GCC runtime of the toolchain)',
    'GCC 16.1.0',
    'GPL-3.0-or-later WITH GCC-exception-3.1',
    [
        rustText('licenses/GCC-exception-3.1.txt'),
        rustText('licenses/GPL-3.0-or-later.txt')
    ]
)
add(
    'firmware',
    'newlib (libc, libm, libgloss of the toolchain)',
    'toolchain 5.0.0',
    'LicenseRef-newlib',
    [],
    { manualText: true }
)

// Subset of the two hinted Roboto faces, rasterized into ips_assets.h.
add('firmware', 'Roboto', '2.001047', 'Apache-2.0', [
    read(path.join(import.meta.dirname, 'notices/roboto.txt'))
])

// htmx is copied into the firmware as a file; its own licence is the one of the project.
const htmx = readFileSync(
    path.join(root, 'src-firmware/firmware/htmx.js.h'),
    'utf8'
)
const htmxVersion = htmx.match(/htmx (\d[\w.]*)/)?.[1]
if (!htmxVersion || !htmx.includes('Zero-Clause BSD'))
    problems.push('htmx.js.h: version or licence line not found')
add('firmware', 'htmx', htmxVersion ?? '?', '0BSD', [
    read(path.join(import.meta.dirname, 'htmx-license.txt'))
])

// ── Write ───────────────────────────────────────────────────────────────
const texts = {}
const out = entries.map((e) => ({
    ...e,
    texts: e.texts.map((text) => {
        const id = createHash('sha1').update(text).digest('hex').slice(0, 10)
        texts[id] = text
        return id
    })
}))
writeFileSync(
    path.join(root, 'src/assets/licenses.json'),
    JSON.stringify({ inputs: inputsHash(root), entries: out, texts }) + '\n'
)
const byKind = Object.groupBy(entries, (e) => e.kind)
console.log(
    Object.entries(byKind)
        .map(([k, v]) => `${k}: ${v.length}`)
        .join(', ') + `, ${Object.keys(texts).length} distinct texts`
)
if (noFile.length)
    console.warn(
        `\n${noFile.length} crates ship no licence file (notice built from Cargo.toml):\n${noFile.join(', ')}`
    )
if (problems.length) {
    console.error(
        `\n${problems.length} licence problem(s):\n` + problems.join('\n')
    )
    process.exit(1)
}
