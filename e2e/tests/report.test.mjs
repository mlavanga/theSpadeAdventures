import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import test from 'node:test'

test('a report arrives whole, however long it is, and says by the exit code whether all went well', () => {
  const module = JSON.stringify(import.meta.resolve('../tools/report.mjs'))
  for (const [ok, code] of [[true, 0], [false, 1]]) {
    const script = `import { finish } from ${module}; finish({ ok: ${ok}, value: 'x'.repeat(1_000_000) })`
    const { status, stdout } = spawnSync(process.execPath, ['--input-type=module', '--eval', script], { encoding: 'utf8', maxBuffer: 4e6 })
    assert.equal(status, code)
    assert.equal(JSON.parse(stdout).value.length, 1_000_000)
  }
})
