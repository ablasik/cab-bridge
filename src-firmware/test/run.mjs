// Compile and run the logic test of the firmware on this computer, with the C++ compiler in CXX or c++.
import { execFileSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '../..')
const test = path.join(root, 'build', 'firmware-test')
const options = { cwd: root, stdio: 'inherit' }
mkdirSync(path.dirname(test), { recursive: true })
execFileSync(
    process.env.CXX ?? 'c++',
    // prettier-ignore
    ['-std=c++17', '-O2', '-Wall', '-Wextra', '-o', test, 'src-firmware/test/test.cpp', 'src-firmware/test/motor.cpp'],
    options
)
execFileSync(test, options)
