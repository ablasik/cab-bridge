// Builds the folder that has to go with every download and every sold module:
// notices, the LGPL text, the exact arduino-pico core, our source, the build steps and
// the template of the written offer (LGPL-2.1, section 6).
//   pnpm release:bundle [--uf2 build/firmware] [--out build/release]
// Run it after pnpm build:firmware on a clean checkout. pnpm release:verify proves that
// the firmware can be built again from the folder.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import {
    cpSync,
    existsSync,
    mkdirSync,
    readdirSync,
    readFileSync,
    rmSync,
    writeFileSync
} from 'node:fs'
import { homedir } from 'node:os'
import path from 'node:path'
import { inputsHash } from './license-inputs.mjs'

const root = path.resolve(import.meta.dirname, '..')
const arg = (name, fallback) => {
    const at = process.argv.indexOf(name)
    return at < 0 ? fallback : process.argv[at + 1]
}
const uf2Dir = path.resolve(root, arg('--uf2', 'build/firmware'))
const version = JSON.parse(
    readFileSync(path.join(root, 'package.json'))
).version
const out = path.resolve(
    root,
    arg('--out', 'build/release'),
    `dragonbridge-${version}-notices`
)
const git = (...args) =>
    execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim()
const sha256 = (file) =>
    createHash('sha256').update(readFileSync(file)).digest('hex')
const fail = (message) => {
    console.error(message)
    process.exit(1)
}

// ── Checks ──────────────────────────────────────────────────────────────
const list = JSON.parse(
    readFileSync(path.join(root, 'src/assets/licenses.json'), 'utf8')
)
if (list.inputs !== inputsHash(root))
    fail('The licence list is out of date. Run pnpm run licenses first.')
if (git('status', '--porcelain', '--untracked-files=no'))
    fail(
        'The working tree has uncommitted changes: the source would not match the firmware.'
    )
const uf2s = existsSync(uf2Dir)
    ? readdirSync(uf2Dir).filter((f) => f.endsWith('.uf2'))
    : []
if (!uf2s.length) fail(`No .uf2 in ${uf2Dir}. Run pnpm build:firmware first.`)

const sketch = readFileSync(
    path.join(root, 'src-firmware/firmware/sketch.yaml'),
    'utf8'
)
const coreVersion = sketch.match(/rp2040:rp2040 \((\d[^)]*)\)/)[1]
const data = [
    path.join(homedir(), 'Library/Arduino15'),
    path.join(homedir(), '.arduino15'),
    path.join(homedir(), 'AppData/Local/Arduino15')
].find(existsSync)
if (!data) fail('Arduino data folder not found: run pnpm build:firmware once.')

// The core as arduino-cli downloaded it. The index names its checksum.
const index = JSON.parse(
    readFileSync(path.join(data, 'package_rp2040_index.json'), 'utf8')
)
const platform = index.packages[0].platforms.find(
    (p) => p.version === coreVersion
)
const zipName = `rp2040-${coreVersion}.zip`
const cached = path.join(data, 'staging/packages', zipName)
if (!existsSync(cached))
    fail(
        `${cached} not found. Download ${platform.url} (SHA-256 ${platform.checksum}) there.`
    )
if (`SHA-256:${sha256(cached)}` !== platform.checksum)
    fail(`${zipName} does not match the checksum of the index.`)

// ── Build the folder ────────────────────────────────────────────────────
rmSync(out, { recursive: true, force: true })
mkdirSync(path.join(out, 'firmware'), { recursive: true })
mkdirSync(path.join(out, 'libraries'))

cpSync(cached, path.join(out, zipName))
const run = (cmd, args) => execFileSync(cmd, args, { encoding: 'utf8' })
writeFileSync(
    path.join(out, 'LICENSE-LGPL-2.1.txt'),
    run('unzip', ['-p', cached, `rp2040-${coreVersion}/LICENSE`])
)
cpSync(
    path.join(root, 'LICENSE'),
    path.join(out, 'LICENSE-DragonBridge-MIT.txt')
)

// Our source: what the firmware is built from, and the scripts that build it.
const commit = git('rev-parse', 'HEAD')
execFileSync(
    'git',
    [
        'archive',
        '--format=tar.gz',
        '-o',
        path.join(out, 'source.tar.gz'),
        'HEAD',
        'src-firmware',
        'scripts',
        'package.json',
        'pnpm-lock.yaml',
        'LICENSE',
        'README.md'
    ],
    { cwd: root }
)

// The three Arduino libraries of sketch.yaml and the metadata of the core.
const internal = path.join(data, 'internal')
const folders = readdirSync(internal)
const libraries = [...sketch.matchAll(/- ([^\n(]+?) \((\d[^)]*)\)\n/g)]
    .filter(([, name]) => !name.startsWith('platform:'))
    .map(([, name, ver]) =>
        folders.find((d) => d.startsWith(`${name.replace(/ /g, '_')}_${ver}_`))
    )
for (const folder of libraries)
    cpSync(path.join(internal, folder), path.join(out, 'libraries', folder), {
        recursive: true
    })
const coreFolder = folders.find((d) =>
    d.startsWith(`rp2040_rp2040_${coreVersion}_`)
)
cpSync(
    path.join(internal, coreFolder, 'installed.json'),
    path.join(out, 'core-installed.json')
)

for (const f of uf2s)
    cpSync(path.join(uf2Dir, f), path.join(out, 'firmware', f))
writeFileSync(
    path.join(out, 'SHA256SUMS.txt'),
    uf2s
        .map((f) => `${sha256(path.join(uf2Dir, f))}  firmware/${f}`)
        .join('\n') + '\n'
)
writeFileSync(
    path.join(out, 'manifest.json'),
    JSON.stringify(
        {
            version,
            commit,
            core: {
                version: coreVersion,
                zip: zipName,
                sha256: sha256(cached),
                url: platform.url,
                folder: coreFolder
            },
            libraries
        },
        null,
        4
    ) + '\n'
)

// NOTICES.txt: every entry of the list, each distinct text once.
const shown = new Map()
const lines = [`DragonBridge ${version}: notices of the software it contains\n`]
for (const e of list.entries) {
    lines.push(
        `\n${'='.repeat(72)}\n${e.kind}: ${e.name} ${e.version}\nLicence: ${e.license}`
    )
    for (const url of e.sources ?? []) lines.push(`Text from: ${url}`)
    if (e.note) lines.push(`Note: ${e.note}`)
    for (const id of e.texts) {
        if (shown.has(id)) lines.push(`\n(text of ${shown.get(id)} above)`)
        else {
            shown.set(id, `${e.name} ${e.version}`)
            lines.push(`\n${list.texts[id]}`)
        }
    }
}
writeFileSync(path.join(out, 'NOTICES.txt'), lines.join('\n') + '\n')

const doc = (name, text) =>
    writeFileSync(path.join(out, name), text.trimStart())
doc(
    'README.txt',
    `
DragonBridge ${version}: what goes with every download and every sold module
=============================================================================

The controller firmware (firmware/*.uf2) contains the arduino-pico core and the
ArduinoCore-API, which are licensed under the GNU LGPL 2.1 (LICENSE-LGPL-2.1.txt).
This folder is the material that licence asks for. The firmware itself is MIT.

  NOTICES.txt                  notices of everything in the app and in the firmware
  LICENSE-LGPL-2.1.txt         the LGPL text (section 6: supply a copy)
  LICENSE-DragonBridge-MIT.txt our own licence
  ${zipName.padEnd(28)} the complete source of the library as built (core ${coreVersion}, SHA-256 in manifest.json)
  libraries/                   the three Adafruit libraries the firmware is built with
  source.tar.gz                our firmware source and the build scripts (commit ${commit.slice(0, 12)})
  firmware/, SHA256SUMS.txt    the firmware as shipped and its checksums
  REBUILD.md                   how to build the same firmware again from this folder (relinking)
  WRITTEN-OFFER.template.txt   the written offer of section 6c, to fill in
  NOTICE-ON-PACKAGE.txt        the notice that must be prominent on the package and the download page

You may modify the firmware and the library for your own use and reverse engineer them for debugging.
`
)
doc(
    'NOTICE-ON-PACKAGE.txt',
    `
Prominent notice (LGPL-2.1, section 6). Put it on the package or the leaflet of every module,
and next to every firmware download:

  The firmware of this device uses the arduino-pico core and the ArduinoCore-API, which are
  covered by the GNU Lesser General Public License 2.1. A copy of the licence, the notices of
  all included software, the source of those libraries and the means to rebuild the firmware
  come with this product / are offered at <ADDRESS OF THE DOWNLOAD PAGE>.
`
)
doc(
    'WRITTEN-OFFER.template.txt',
    `
Written offer (LGPL-2.1, section 6c). Needed when a sold module does not carry this folder
with it. Fill in the three fields, print it on the leaflet of the module.

  The firmware of this device uses the arduino-pico core ${coreVersion} and the ArduinoCore-API,
  covered by the GNU LGPL 2.1. For at least three years from the date you received this
  device, <NAME OF THE SELLER> will give you, for a charge of no more than the cost of
  performing the distribution, a copy of the complete source code of those libraries and of
  the firmware source and build scripts, with the information needed to rebuild the firmware
  (the contents of the folder "dragonbridge-${version}-notices").
  Write to: <POSTAL ADDRESS> or <E-MAIL ADDRESS>.
`
)
doc(
    'REBUILD.md',
    `
# Rebuild the firmware from this folder

This proves and lets you do the relinking of LGPL-2.1, section 6. Needs Node.js (tested with 26)
and the Arduino command line tool 1.4.1 (it ships with Arduino IDE 2). The compiler is
the RISC-V toolchain that arduino-cli downloads by itself for the core (package
pqt-gcc-riscv 5.0.0-9576866, GCC 16.1.0, newlib 4.6.0).

1. Unpack \`source.tar.gz\` into a new folder.
2. Make a data folder for arduino-cli and set \`ARDUINO_DIRECTORIES_DATA\` to it.
3. Unpack \`${zipName}\` into \`<data>/internal/${coreFolder}/\`
   (the content of the \`rp2040-${coreVersion}\` folder inside the zip) and copy \`core-installed.json\`
   there as \`installed.json\`. Copy the folders of \`libraries/\` into \`<data>/internal/\`.
   Without steps 2 and 3, arduino-cli downloads the identical core itself
   (${platform.url}, ${platform.checksum}).
4. In the unpacked source run \`node src-firmware/build.mjs\`. The images appear in \`build/firmware\`.
5. Compare with \`SHA256SUMS.txt\`. Built on another system the first 512 bytes may differ, a filler block of the tool that writes the file; everything after them is the same. To use a modified library, edit it in step 3 before building.

\`pnpm release:verify <this folder>\` does all of it and compares the result.
`
)

const size = (p) => readdirSync(p).length
console.log(
    `${out}\n${size(out)} entries; core ${coreVersion}, commit ${commit.slice(0, 12)}`
)
