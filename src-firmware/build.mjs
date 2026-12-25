// Compile the firmware for the Pico 2, the Pico 2 W and the haptic board of a lever into build/firmware/*.uf2.
import { execFile } from 'node:child_process'
import { createHash } from 'node:crypto'
import {
    copyFileSync,
    existsSync,
    mkdirSync,
    readdirSync,
    readFileSync
} from 'node:fs'
import { homedir } from 'node:os'
import path from 'node:path'
import { promisify } from 'node:util'

const run = promisify(execFile)
const root = path.resolve(import.meta.dirname, '..')
const out = path.join(root, 'build', 'firmware')
const IDE = 'resources/app/lib/backend/resources/arduino-cli'

// Arduino IDE 2 ships the CLI, so a separate install is not needed.
const cli = [
    process.env.ARDUINO_CLI,
    `/Applications/Arduino IDE.app/Contents/R${IDE.slice(1)}`,
    path.join(homedir(), 'AppData/Local/Programs/Arduino IDE', `${IDE}.exe`),
    path.join('C:/Program Files/Arduino IDE', `${IDE}.exe`)
].find((p) => p && existsSync(p))

// The haptic board takes the registers of the bus from the other firmware.
const shared = path.join(root, 'src-firmware', 'firmware')
// The desk carries the firmware of its levers.
const images = path.join(root, 'build', 'firmware-work', 'haptic')
// Where arduino-cli keeps the core and the libraries.
const arduinoData = [
    process.env.ARDUINO_DIRECTORIES_DATA,
    path.join(homedir(), 'Library/Arduino15'),
    path.join(homedir(), '.arduino15'),
    path.join(homedir(), 'AppData/Local/Arduino15')
].find((p) => p && existsSync(p))

/** The number by which a desk sees that a haptic board has another firmware than the one it carries. */
function hapticNumber() {
    const sketch = path.join(root, 'src-firmware', 'haptic')
    const own = readdirSync(sketch)
        .filter((f) => /\.(h|ino|cpp|yaml)$/.test(f))
        .sort()
        .map((f) => path.join(sketch, f))
    const taken = ['feels.h', 'haptic_bus.h', 'protocol.h']
    const hash = createHash('sha256')
    for (const f of [...own, ...taken.map((f) => path.join(shared, f))])
        hash.update(readFileSync(f, 'utf8').replaceAll('\r\n', '\n'))
    return hash.digest().readUInt16LE()
}

async function build(name, board, define = '') {
    const sketch = path.join(root, 'src-firmware', name)
    // Inside the checkout, so builds in two worktrees cannot mix.
    const dir = path.join(root, 'build', 'firmware-work', board)
    const args = ['compile', '--profile', board, '--warnings', 'default']
    // Without the folders of this computer in the file, so that the same source gives the same
    // image anywhere (the last matching map wins).
    const maps = [
        [homedir(), '.'],
        [arduinoData, '/arduino-data'],
        [sketch, '/sketch-source'],
        [dir, '/build']
    ]
        .filter(([from]) => from)
        .map(([from, to]) => `-ffile-prefix-map=${from}=${to}`)
        .join(' ')
    for (const flags of ['compiler.c.extra_flags', 'compiler.cpp.extra_flags'])
        args.push('--build-property', `${flags}=${maps} ${define}`)
    await run(cli ?? 'arduino-cli', [...args, '--build-path', dir, sketch], {
        maxBuffer: 1 << 26
    })
    const file = path.join(out, `dragonbridge-${board}.uf2`)
    copyFileSync(path.join(dir, `${name}.ino.uf2`), file)
    console.log(path.relative(root, file))
}

mkdirSync(out, { recursive: true })
try {
    // The first build downloads the toolchain and libraries, which must not run twice at once.
    const number = `-DHAPTIC_FIRMWARE=${hapticNumber()}`
    await build('haptic', 'haptic', `"-I${shared}" ${number}`)
    // The hash builds the desk again when only the image changed.
    const hash = createHash('sha256')
        .update(readFileSync(path.join(images, 'haptic.ino.bin')))
        .digest('hex')
        .slice(0, 16)
    const desk = `"-Wa,-I${images}" -DHAPTIC_BUILD=${hash} ${number}`
    await Promise.all(
        ['pico2', 'pico2w'].map((board) => build('firmware', board, desk))
    )
} catch (e) {
    console.error(e.stderr || e.message)
    process.exit(1)
}
