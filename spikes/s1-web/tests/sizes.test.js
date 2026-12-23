import assert from 'node:assert/strict'
import { test } from 'node:test'
import { againstBudget, BUDGET_BYTES, median, packedSizes } from '../tools/sizes.mjs'

test('the packed sizes of a bundle are the sums over its files', async () => {
  const text = Buffer.from('liana '.repeat(5000))
  const noise = Buffer.from(Array.from({ length: 5000 }, (_, i) => (i * 7919 * (i + 13)) & 255))
  const one = await packedSizes([text])
  const both = await packedSizes([text, noise])
  assert.equal(both.plain, 35_000)
  assert.ok(one.gzip < 1000 && one.brotli < 1000, 'repeated text becomes small')
  assert.ok(both.gzip > one.gzip && both.brotli > one.brotli)
})

test('the budget is 15 MB in the decimal sense, which is the stricter reading', () => {
  assert.equal(BUDGET_BYTES, 15_000_000)
  assert.deepEqual(againstBudget(12_000_000), { share: 0.8, within: true })
  assert.equal(againstBudget(15 * 1024 * 1024).within, false)
})

test('the median ignores one slow run', () => {
  assert.equal(median([900, 100, 120]), 120)
  assert.equal(median([1, 2, 3, 4]), 2.5)
})
