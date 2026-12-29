import assert from 'node:assert/strict'
import { test } from 'node:test'
import config from '../site/vite.config.ts'

test('site MDX keeps source mappings and leaves raw guide imports to Vite', async () => {
    const mdx = config.plugins.find(
        (plugin) => plugin.name === '@mdx-js/rollup'
    )
    const source = '# Próba\n'
    const id = 'guide.mdx'
    const result = await mdx.transform(source, id)
    assert.match(result.code, /MDXContent/)
    const map = JSON.parse(result.map)
    assert.equal(map.version, 3)
    assert.ok(map.mappings.length > 0)
    assert.deepEqual(map.sources, [id])
    assert.equal(await mdx.transform(source, id + '?raw'), null)
    assert.equal(await mdx.transform(source, 'other.ts'), null)
})
