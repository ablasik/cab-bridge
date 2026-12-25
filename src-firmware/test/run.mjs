// Compile and run the logic tests of the firmware on this computer, with the C++ compiler in CXX or c++.
import { execFileSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '../..')
const out = path.join(root, 'build', 'firmware-tests')
const options = { cwd: root, stdio: 'inherit' }
mkdirSync(out, { recursive: true })
for (const name of ['test', 'haptic']) {
    const test = path.join(out, name)
    execFileSync(
        process.env.CXX ?? 'c++',
        // prettier-ignore
        ['-std=c++17', '-O2', '-Wall', '-Wextra', '-Isrc-firmware/firmware', '-o', test, `src-firmware/test/${name}.cpp`],
        options
    )
    execFileSync(test, options)
}
