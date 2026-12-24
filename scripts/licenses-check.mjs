// Stops a release when a dependency changed and the licence list was not made again.
//   pnpm licenses:check
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { inputsHash } from './license-inputs.mjs'

const root = path.resolve(import.meta.dirname, '..')
const { inputs } = JSON.parse(
    readFileSync(path.join(root, 'src/assets/licenses.json'), 'utf8')
)
if (inputs !== inputsHash(root)) {
    console.error(
        'The licence list is out of date: a lock file, the firmware libraries or the decisions changed.\nRun pnpm run licenses and commit src/assets/licenses.json.'
    )
    process.exit(1)
}
