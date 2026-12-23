import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { appendFileSync, cpSync, readdirSync, writeFileSync } from 'node:fs'
import { basename, delimiter, dirname, join } from 'node:path'
import test from 'node:test'
import { temporaryFolder } from './helpers.mjs'

const HERE = basename(import.meta.dirname)
const TESTS = readdirSync(import.meta.dirname).filter(name => name.endsWith('.test.mjs')).sort()

/** A copy of this package in which every test file holds one test with the name of the file. So nothing starts itself. */
function stubPackage(t) {
  const folder = temporaryFolder(t)
  cpSync(join(import.meta.dirname, '..'), folder, { recursive: true })
  for (const name of TESTS) writeFileSync(join(folder, HERE, name), `import test from 'node:test'\ntest('${name}', () => {})\n`)
  return folder
}

/** Exit code and names of all results when this version of Node is started with `args`. */
function start(args, cwd) {
  const PATH = `${dirname(process.execPath)}${delimiter}${process.env.PATH}` // the script says `node`: that is this one
  const env = { ...process.env, PATH, NODE_OPTIONS: '--test-reporter=tap' }
  delete env.NODE_TEST_CONTEXT // set for this file by the runner around it; a runner that inherits it runs no test
  const { status, stdout } = spawnSync(process.execPath, args, { cwd, encoding: 'utf8', env })
  return { status, results: [...stdout.matchAll(/^(?:not )?ok \d+ - (.*)$/gm)].map(([, name]) => name).sort() }
}

// Versions of Node differ in how they find tests (see index.mjs): run this file with each version that matters.
const WAYS = {
  'the test script': folder => start(['--run', 'test'], folder), // what `npm test` starts, without a need for npm
  'node --test <folder>': folder => start(['--test', `${basename(folder)}/`], dirname(folder)),
}
for (const [way, run] of Object.entries(WAYS)) {
  test(`${way} runs every test once and fails when one of them does`, t => {
    const folder = stubPackage(t)
    assert.deepEqual(run(folder), { status: 0, results: TESTS })
    appendFileSync(join(folder, HERE, TESTS[0]), `test('fails', () => { throw new Error('on purpose') })\n`)
    assert.deepEqual(run(folder), { status: 1, results: [...TESTS, 'fails'].sort() })
  })
}
