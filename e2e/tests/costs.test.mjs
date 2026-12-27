import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import test from 'node:test'
import { setTimeout as sleep } from 'node:timers/promises'
import { clocks, costs, memory } from '../play/costs.mjs'

const skip = process.platform !== 'linux'

test('the work of a program counts on all its threads, and nobody guesses which part of it was the drawing', { skip }, async () => {
  // Its first thread sleeps, another one works: so does the desktop program.
  const worker = 'while (true);'
  const program = spawn(process.execPath, ['-e', `new (require('node:worker_threads').Worker)('${worker}', { eval: true })`])
  try {
    // Starting alone costs a fifth of this (190 ms). While others need the computer as well, it takes longer.
    const wanted = 1000
    let found = costs()
    for (const end = Date.now() + 30_000; found.processor < wanted && Date.now() < end; found = costs()) await sleep(50)
    assert.ok(found.processor >= wanted, `${found.processor} ms`)
    assert.deepEqual([found.game, found.drawing], [null, null])
  } finally {
    program.kill('SIGKILL')
  }
})

test('only the largest page of a browser counts, with everything that it holds', { skip }, async () => {
  assert.equal(memory(), null, 'no browser is running')
  // Two programs that call themselves pages of a browser. One of them holds 300 MB, and says so.
  const page = megabytes => spawn(process.execPath,
    ['-e', `const held = Buffer.alloc(${megabytes} * 2 ** 20, 1); console.log(held.length); setInterval(() => held[0], 1000)`, '--', '--type=renderer'],
    { stdio: ['ignore', 'pipe', 'inherit'] })
  const pages = [page(300), page(1)]
  try {
    await Promise.all(pages.map(({ stdout }) => once(stdout, 'data')))
    const found = memory()
    assert.ok(found > 300 && found < 420, `${found} MB`)
  } finally {
    for (const page of pages) page.kill('SIGKILL')
  }
})

test('the clock is measured by the highest one, or nobody says it', () => {
  // With a boost that the system does not count it may be far above that, but a wrong unit would be a factor of a thousand.
  for (const [name, share] of Object.entries(clocks())) assert.ok(share === null || (share > 0 && share < 300), `${name}: ${share} %`)
})
