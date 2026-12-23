import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { RIG, characterJson, packGlb, runTool, temporaryFolder } from './helpers.mjs'

function files(t) {
  const folder = temporaryFolder(t)
  const save = (name, { json, binary }) => {
    writeFileSync(join(folder, name), packGlb(json, binary))
    return join(folder, name)
  }
  const clips = { Idle_Loop: { pelvis: { translation: [[0, 0, 0, 0.9], [2.5, 0, 0, 0.9]] }, thigh: { rotation: [[0, 0, 0, 1, 0]] } } }
  return {
    body: save('body.glb', characterJson()),
    shortBody: save('short.glb', characterJson({ rig: RIG.filter(joint => joint.name !== 'thigh') })),
    clips: save('clips.glb', characterJson({ meshes: [], clips })),
  }
}

test('prints JSON about a file', t => {
  const { body, clips } = files(t)
  const shown = runTool('inspect.mjs', [body])
  assert.equal(shown.status, 0, shown.stderr)
  const report = JSON.parse(shown.stdout)
  assert.equal(report.file, body)
  assert.equal(report.sha256, createHash('sha256').update(readFileSync(body)).digest('hex'))
  assert.equal(report.skins[0].joints, 5)
  assert.equal(report.triangles, 5)
  assert.deepEqual(JSON.parse(runTool('inspect.mjs', [clips]).stdout).clips, [{ name: 'Idle_Loop', duration: 2.5, tracks: 2 }])
})

test('compares a body with animations', t => {
  const { body, shortBody, clips } = files(t)
  assert.deepEqual(JSON.parse(runTool('inspect.mjs', ['--compare', body, clips]).stdout).missing, [])
  const lacking = runTool('inspect.mjs', ['--compare', shortBody, clips])
  assert.equal(lacking.status, 0, lacking.stderr)
  assert.deepEqual(JSON.parse(lacking.stdout).missing, ['thigh'])
})

test('says what is wrong with the call or the file', t => {
  const folder = temporaryFolder(t)
  for (const args of [[], ['--compare', 'one.glb'], ['a.glb', 'b.glb'], ['--unknown', 'a.glb']]) {
    const { status, stdout, stderr } = runTool('inspect.mjs', args)
    assert.equal(status, 2, args.join(' '))
    assert.match(stderr, /Usage/)
    assert.equal(stdout, '')
  }
  const missing = runTool('inspect.mjs', [join(folder, 'missing.glb')])
  assert.equal(missing.status, 1)
  assert.match(missing.stderr, /missing\.glb/)
  assert.doesNotMatch(missing.stderr, /at .*\.mjs/)
})
