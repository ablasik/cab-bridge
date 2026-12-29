import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import path from 'node:path'

/** Everything the list of licences is made from. A change in one of them makes the list stale. */
export const INPUTS = [
    'pnpm-lock.yaml',
    'src-tauri/Cargo.lock',
    'src-firmware/firmware/sketch.yaml',
    'src-firmware/firmware/htmx.js.h',
    'scripts/license-decisions.json',
    'scripts/notices/roboto.txt',
    'scripts/notices/sources.json'
]

export function inputsHash(root) {
    const hash = createHash('sha256')
    for (const file of INPUTS)
        hash.update(file + '\0').update(readFileSync(path.join(root, file)))
    return hash.digest('hex')
}
