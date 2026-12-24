import assert from 'node:assert/strict'
import { test } from 'node:test'
import { judge } from './license-policy.mjs'

test('a choice of terms takes the permissive one, a conjunction needs all', () => {
    assert.equal(judge('MIT'), 'ok')
    assert.equal(judge('MIT/Apache-2.0'), 'ok')
    assert.equal(judge('(MIT OR Apache-2.0) AND Unicode-3.0'), 'ok')
    assert.equal(judge('GPL-3.0-only OR MIT'), 'ok')
    assert.equal(judge('MIT AND LGPL-2.1-or-later'), 'copyleft')
    assert.equal(judge('MPL-2.0'), 'copyleft')
    assert.equal(judge('GPL-2.0-only OR LGPL-3.0-only'), 'copyleft')
})

test('anything else needs a look', () => {
    assert.equal(judge('SEE LICENSE IN LICENSE.md'), 'unknown')
    assert.equal(judge('Apache-2.0 WITH LLVM-exception'), 'unknown')
    assert.equal(judge('MIT AND'), 'unknown')
    assert.equal(judge('(MIT'), 'unknown')
    assert.equal(judge('MIT AND Mystery-1.0'), 'unknown')
})
