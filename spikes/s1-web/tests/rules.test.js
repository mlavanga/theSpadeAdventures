import assert from 'node:assert/strict'
import { test } from 'node:test'
import { judge } from '../tools/rules.mjs'

/** What a good run in Chrome on this laptop reports, shortened. */
const run = () => ({
  errors: [],
  value: {
    messages: [],
    loading: false,
    url: 'http://localhost:1234/',
    state: {
      ready: true, bundle: 'gl', backend: 'Gl', frames: 75, error: null,
      canvas: { width: 1372, height: 651 }, engineSize: { width: 1372, height: 651 },
      css: { width: 1247.27, height: 591.82 }, dpr: 1.1, pipelines: { ready: 7, waiting: 0, failed: [] },
      log: ['WARN bevy_pbr::ssao: ScreenSpaceAmbientOcclusionPlugin not loaded.'],
      boot: { choice: { bundle: 'gl', reason: 'no-adapter', messages: [] }, probe: { webgl2: { renderer: 'x' } } },
    },
  },
})
const EXPECTED = { bundle: 'gl', reason: 'no-adapter' }
const broken = (report, expected = EXPECTED) => judge(report, expected).filter(rule => !rule.ok).map(rule => rule.rule)
const changed = change => {
  const report = run()
  change(report.value.state, report)
  return report
}

test('a good run passes every rule', () => {
  assert.deepEqual(broken(run()), [])
  assert.ok(judge(run(), EXPECTED).length >= 8, 'and there are rules to pass')
})

test('each fault breaks the rule that names it', () => {
  const faults = {
    'page opened': (_, report) => (report.failure = 'TimeoutError'),
    'no page error': (_, report) => report.errors.push('RuntimeError: unreachable'),
    'bundle gl': state => (state.boot.choice.bundle = 'gpu'),
    'reason no-adapter': state => (state.boot.choice.reason = 'requested'),
    ready: state => (state.ready = false),
    'at least 60 frames': state => (state.frames = 59),
    'no engine error': state => (state.error = 'Validation: x'),
    'canvas = CSS x DPR within 1 px': state => (state.canvas.width = state.engineSize.width = 1247),
    'engine draws the canvas size': state => (state.engineSize.height = 600),
    'messages []': (_, report) => report.value.messages.push({ name: 'https', text: '…' }),
    'loading line gone': (_, report) => (report.value.loading = true),
  }
  for (const [rule, change] of Object.entries(faults)) assert.deepEqual(broken(changed(change)), [rule])
})

test('an engine that logs an error or cannot compile a pipeline has an engine error', () => {
  assert.deepEqual(broken(changed(state => state.log.push('ERROR wgpu: lost'))), ['no engine error'])
  assert.deepEqual(broken(changed(state => state.pipelines.failed.push('fxaa: x'))), ['no engine error'])
})

test('the program itself has to confirm the bundle, and the bundle its graphics interface', () => {
  assert.deepEqual(broken(changed(state => (state.bundle = 'gpu'))), ['bundle gl'])
  assert.deepEqual(broken(changed(state => (state.backend = 'BrowserWebGpu'))), ['bundle gl'])
  const webgpu = changed(state => {
    state.bundle = state.boot.choice.bundle = 'gpu'
    state.backend = 'BrowserWebGpu'
  })
  assert.deepEqual(broken(webgpu, { ...EXPECTED, bundle: 'gpu' }), [])
})

test('full screen asks for the size of the screen', () => {
  const full = changed(state => {
    state.canvas = state.engineSize = { width: 1920, height: 1080 }
    state.css = { width: 1745.45, height: 981.82 }
  })
  assert.deepEqual(broken(full, { ...EXPECTED, pixels: [1920, 1080] }), [])
  assert.deepEqual(broken(run(), { ...EXPECTED, pixels: [1920, 1080] }), ['canvas 1920x1080'])
})

/** A page that shows a message instead of the game. */
const stopped = (message, boot) => ({
  errors: [], value: { loading: false, messages: [{ name: message, text: '…' }], state: { ready: false, boot } },
})

test('a run that waits for the player has shown its message and started nothing', () => {
  const waiting = stopped('software', { choice: { bundle: 'gl', reason: 'no-adapter' }, timeline: { probed: 90 } })
  const expected = { bundle: 'gl', reason: 'no-adapter', messages: ['software'], outcome: 'waits' }
  assert.deepEqual(broken(waiting, expected), [])
  waiting.value.state.boot.timeline.started = 900
  assert.deepEqual(broken(waiting, expected), ['bundle gl waits for the player'])
})

test('a bundle that must fail has said why', () => {
  const failed = stopped('failure', { choice: { bundle: 'gl', reason: 'no-adapter' }, failure: 'Error: stub: refuses to start' })
  const expected = { bundle: 'gl', reason: 'no-adapter', messages: ['failure'], outcome: 'fails' }
  assert.deepEqual(broken(failed, expected), [])
  failed.value.state.boot.failure = null
  assert.deepEqual(broken(failed, expected), ['bundle gl fails with a reason'])
})

test('messages must not cover each other', () => {
  const report = stopped('software', { choice: { bundle: 'gl', reason: 'insecure-origin' }, timeline: { probed: 90 } })
  const [software, https] = [{ left: 200, top: 260, right: 900, bottom: 560 }, { left: 100, top: 10, right: 1000, bottom: 200 }]
  report.value.messages = [{ name: 'software', text: '…', box: software }, { name: 'https', text: '…', box: https }]
  const expected = { bundle: 'gl', reason: 'insecure-origin', messages: ['software', 'https'], outcome: 'waits' }
  assert.deepEqual(broken(report, expected), [])
  https.bottom = 300
  assert.deepEqual(broken(report, expected), ['messages do not cover each other'])
})

test('a run that must not start is judged by its message only', () => {
  const refused = stopped('webgl', { choice: { bundle: null, reason: 'no-webgl2' } })
  assert.deepEqual(broken(refused, { bundle: null, reason: 'no-webgl2', messages: ['webgl'] }), [])
  assert.deepEqual(broken(refused, { bundle: null, reason: 'no-webgl2', messages: ['software'] }), ['messages [software]'])
})

test('a run that reports nothing fails instead of passing by accident', () => {
  assert.ok(broken({ errors: [], failure: 'browser did not start' }).length > 5)
  assert.ok(broken({}).includes('page opened'))
})

test('errors of a bundle that has to fail are expected', () => {
  const report = changed((_, report) => report.errors.push('RuntimeError: unreachable'))
  assert.deepEqual(broken(report, { ...EXPECTED, pageErrors: true }), [])
})
