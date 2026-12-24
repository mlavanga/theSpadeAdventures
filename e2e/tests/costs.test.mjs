import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import test from 'node:test'
import { setTimeout as sleep } from 'node:timers/promises'
import { clocks, costs } from '../play/costs.mjs'

const skip = process.platform !== 'linux'

test('the work of a program counts on all its threads, and nobody guesses which part of it was the drawing', { skip }, async () => {
  // Its first thread sleeps, another one works: so does the desktop program.
  const worker = 'while (true);'
  const program = spawn(process.execPath, ['-e', `new (require('node:worker_threads').Worker)('${worker}', { eval: true })`])
  try {
    await sleep(700)
    const before = costs()
    await sleep(700)
    const after = costs()
    assert.ok(after.processor - before.processor > 100, `${after.processor - before.processor} ms`)
    assert.deepEqual([after.game, after.drawing], [null, null])
  } finally {
    program.kill('SIGKILL')
  }
})

test('the clock is a part of the highest one, or nobody says it', () => {
  for (const [name, share] of Object.entries(clocks())) assert.ok(share === null || (share > 0 && share < 130), `${name}: ${share} %`)
})
