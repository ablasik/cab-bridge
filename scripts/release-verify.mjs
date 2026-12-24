// Proves that the firmware can be built again from the folder made by release-bundle.mjs
// (the relinking of LGPL-2.1, section 6): unpacks the source, puts the core and the libraries
// of the folder into a fresh arduino-cli data folder, builds and compares the checksums.
//   pnpm release:verify build/release/dragonbridge-<version>-notices
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import {
    cpSync,
    existsSync,
    mkdirSync,
    mkdtempSync,
    readdirSync,
    readFileSync,
    rmSync
} from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import path from 'node:path'

const bundle = path.resolve(process.argv[2] ?? '')
if (!existsSync(path.join(bundle, 'manifest.json')))
    throw new Error('Usage: node scripts/release-verify.mjs <release folder>')
const manifest = JSON.parse(
    readFileSync(path.join(bundle, 'manifest.json'), 'utf8')
)
const work = mkdtempSync(path.join(tmpdir(), 'dragonbridge-relink-'))
const sh = (cmd, args, opts = {}) =>
    execFileSync(cmd, args, { stdio: 'inherit', ...opts })

try {
    // Our source, from the tarball.
    const src = path.join(work, 'src')
    mkdirSync(src)
    sh('tar', ['-xzf', path.join(bundle, 'source.tar.gz'), '-C', src])

    // A data folder that knows only what the folder gives. The compiler packages are the ones
    // arduino-cli fetched for the core, taken from the normal data folder to save the download.
    const data = path.join(work, 'data')
    const internal = path.join(data, 'internal')
    mkdirSync(internal, { recursive: true })
    const normal = [
        path.join(homedir(), 'Library/Arduino15'),
        path.join(homedir(), '.arduino15'),
        path.join(homedir(), 'AppData/Local/Arduino15')
    ].find(existsSync)
    for (const d of readdirSync(path.join(normal, 'internal')))
        if (d.startsWith('rp2040_pqt-'))
            cpSync(path.join(normal, 'internal', d), path.join(internal, d), {
                recursive: true
            })
    const core = path.join(internal, manifest.core.folder)
    sh('unzip', ['-q', path.join(bundle, manifest.core.zip), '-d', work])
    cpSync(path.join(work, `rp2040-${manifest.core.version}`), core, {
        recursive: true
    })
    cpSync(
        path.join(bundle, 'core-installed.json'),
        path.join(core, 'installed.json')
    )
    for (const lib of manifest.libraries)
        cpSync(path.join(bundle, 'libraries', lib), path.join(internal, lib), {
            recursive: true
        })

    // Build with that folder only.
    const env = {
        ...process.env,
        ARDUINO_DIRECTORIES_DATA: data,
        TMPDIR: path.join(work, 'tmp')
    }
    mkdirSync(env.TMPDIR)
    sh('node', [path.join(src, 'src-firmware/build.mjs')], { env, cwd: src })

    // Compare.
    let bad = 0
    for (const line of readFileSync(path.join(bundle, 'SHA256SUMS.txt'), 'utf8')
        .trim()
        .split('\n')) {
        const [sum, file] = line.split(/\s+/)
        const got = createHash('sha256')
            .update(readFileSync(path.join(src, 'build', file)))
            .digest('hex')
        console.log(
            `${got === sum ? 'same     ' : 'DIFFERENT'} ${path.basename(file)}`
        )
        if (got !== sum) bad++
    }
    if (bad) process.exitCode = 1
} finally {
    rmSync(work, { recursive: true, force: true })
}
