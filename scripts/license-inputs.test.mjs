import assert from 'node:assert/strict'
import { cpSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { test } from 'node:test'
import { INPUTS, inputsHash } from './license-inputs.mjs'

const root = path.resolve(import.meta.dirname, '..')

test('the licence list is stale as soon as one of its inputs changes', () => {
    const copy = mkdtempSync(path.join(tmpdir(), 'licenses-'))
    try {
        for (const file of INPUTS)
            cpSync(path.join(root, file), path.join(copy, file), {
                recursive: true
            })
        const before = inputsHash(copy)
        assert.equal(before, inputsHash(root))
        writeFileSync(path.join(copy, 'src-tauri/Cargo.lock'), 'changed')
        assert.notEqual(inputsHash(copy), before)
    } finally {
        rmSync(copy, { recursive: true })
    }
})
