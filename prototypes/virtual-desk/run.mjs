// Build the firmware for this computer and run the scenarios against the app logic: pnpm virtual-desk [name...]
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '../..')
const out = path.join(root, 'build', 'virtual-desk')
const include = path.join(out, 'include')
const options = { cwd: root, stdio: 'inherit' }

// host.h stands for all of them.
// prettier-ignore
const HEADERS = [
    'Arduino.h', 'Wire.h', 'WiFi.h', 'SPI.h', 'Joystick.h', 'NCMEthernetlwIP.h', 'SimpleMDNS.h', 'tusb.h',
    'WebServer.h', 'Adafruit_ST7796S.h', 'hardware/flash.h', 'hardware/watchdog.h', 'pico/mutex.h', 'lwip/netif.h'
]
for (const header of HEADERS) {
    const file = path.join(include, header)
    mkdirSync(path.dirname(file), { recursive: true })
    writeFileSync(file, '#include "host.h"\n')
}

// dhcp.c needs the network code of the Pico, everything else is the firmware as it is.
const firmware = 'src-firmware/firmware'
const sources = [
    ...['firmware.ino', 'inputs.cpp', 'net.cpp', 'display.cpp', 'web.cpp'].map(
        (f) => `${firmware}/${f}`
    ),
    'prototypes/virtual-desk/host.cpp'
]
try {
    // The motors of the levers need the speed more than the checks.
    const motor = path.join(out, 'motor.o')
    execFileSync(
        process.env.CXX ?? 'c++',
        // prettier-ignore
        ['-std=c++17', '-O2', '-Wall', '-Wextra', `-I${firmware}`, '-c', '-o', motor, 'prototypes/virtual-desk/motor.cpp'],
        options
    )
    execFileSync(
        process.env.CXX ?? 'c++',
        // prettier-ignore
        [
            '-std=c++17', '-O1', '-g', '-Wall', '-Wextra', '-pthread',
            '-fsanitize=address,undefined', '-fno-sanitize-recover=undefined',
            `-I${include}`, '-Iprototypes/virtual-desk', `-I${firmware}`,
            '-o', path.join(out, 'firmware'), motor, '-x', 'c++', ...sources
        ],
        options
    )
    execFileSync(
        'cargo',
        // prettier-ignore
        [
            'run', '--quiet', '--manifest-path', 'src-tauri/Cargo.toml', '--locked',
            '--example', 'virtual-desk', '--', ...process.argv.slice(2)
        ],
        { ...options, env: { ...process.env, VIRTUAL_DESK: out } }
    )
} catch (e) {
    process.exit(e.status || 1)
}
