import assert from 'node:assert/strict'
import { test } from 'node:test'
import { CONFIGURATIONS, EFFECTS, judge, readList } from '../tools/verdict.mjs'

/** A run in which the renderer draws everything that was asked for. */
const run = (fx, { inactive = [], cut, log = [] } = {}) => {
  const { effects, cascades } = readList(fx)
  return {
    errors: [],
    value: {
      state: {
        ready: true, bundle: 'gl', error: null, log, pipelines: { failed: [] },
        cascades: { requested: cascades, active: cut ?? cascades },
        effects: Object.fromEntries(EFFECTS.map(name => [name, { requested: effects.includes(name), active: effects.includes(name) && !inactive.includes(name) }])),
      },
    },
  }
}
const SEEN = { changed: 0.2, mean: 4, max: 90 }
const SAME = { changed: 0, mean: 0, max: 0 }
/** The verdict about the last effect of the list, or about the whole list with `tier`. */
const verdict = (report, fx, { difference = SEEN, noise = SAME, tier = false, bundle = 'gl' } = {}) => {
  const { effects, cascades } = readList(fx)
  return judge({ report, bundle, effects: tier ? effects : effects.slice(-1), cascades, difference, noise })
}

const NO_SSAO = 'WARN bevy_pbr::ssao: ScreenSpaceAmbientOcclusionPlugin not loaded. GPU lacks support: x.'
const NO_SKY = 'WARN bevy_pbr::atmosphere: AtmospherePlugin not loaded. GPU lacks support for compute shaders.'
const ONE_CASCADE = 'WARN bevy_pbr::render::light: The number of cascades configured for a directional light exceeds the supported limit of 1.'

test('a list of effects is read like the program reads it', () => {
  assert.deepEqual(readList('shadows:3,taa'), { effects: ['shadows', 'taa'], cascades: 3 })
  assert.deepEqual(readList('fog'), { effects: ['fog'], cascades: 0 })
  assert.deepEqual(readList('none'), { effects: [], cascades: 0 })
})

test('an effect works when the renderer draws it and the picture shows it', () => {
  assert.deepEqual(verdict(run('shadows:1,fxaa'), 'shadows:1,fxaa'), { verdict: 'works', why: 'changes 20.0 % of the picture' })
})

test('an effect that the engine refuses is not available, in the words of the engine', () => {
  const report = run('shadows:1,ssao', { inactive: ['ssao'], log: ['INFO bevy_render: x', NO_SSAO] })
  assert.deepEqual(verdict(report, 'shadows:1,ssao', { difference: SAME }), { verdict: 'not available', why: NO_SSAO })
})

test('a refused effect that does harm when it is asked for anyway says so', () => {
  const spoils = run('hdr,atmosphere', { inactive: ['atmosphere'], log: [NO_SKY] })
  assert.deepEqual(verdict(spoils, 'hdr,atmosphere'),
    { verdict: 'not available', why: `${NO_SKY} Asking for it anyway changes 20.0 % of the picture` })
  const stops = run('hdr,atmosphere', { inactive: ['atmosphere'], log: [NO_SKY] })
  stops.value.state.error = 'Validation: too many bindings'
  assert.deepEqual(verdict(stops, 'hdr,atmosphere'),
    { verdict: 'not available', why: `${NO_SKY} Asking for it anyway stops the renderer: Validation: too many bindings` })
})

test('an effect that is missing without a word from the engine is broken', () => {
  const report = run('taa', { inactive: ['taa'], log: [NO_SSAO] })
  assert.deepEqual(verdict(report, 'taa', { difference: SAME }), { verdict: 'broken', why: 'the renderer does not draw taa and the engine gives no reason' })
})

test('an effect that changes nothing is broken', () => {
  assert.match(verdict(run('contact'), 'contact', { difference: SAME }).why, /no visible difference/)
  const noise = { changed: 0.02, mean: 1, max: 30 }
  assert.equal(verdict(run('contact'), 'contact', { difference: { ...noise }, noise }).verdict, 'broken')
  assert.equal(verdict(run('contact'), 'contact', { difference: { ...noise, changed: 0.03 }, noise }).verdict, 'works')
})

test('a run that fails is broken and carries the message', () => {
  const faults = [
    ['TimeoutError: waited', report => (report.failure = 'TimeoutError: waited')],
    ['Validation: x', report => (report.value.state.error = 'Validation: x')],
    ['taa_pipeline: cannot compile', report => report.value.state.pipelines.failed.push('taa_pipeline: cannot compile')],
    ['RuntimeError: unreachable', report => report.errors.push('RuntimeError: unreachable')],
    ['ERROR wgpu: lost', report => report.value.state.log.push('ERROR wgpu: lost')],
    ['Validation: too many textures', report => (report.value.state.boot = { request: { backend: 'gl', gpuFailure: 'Validation: too many textures' } })],
    ['never drew a complete frame', report => (report.value.state.ready = false)],
  ]
  for (const [message, change] of faults) {
    const report = run('taa')
    change(report)
    assert.deepEqual(verdict(report, 'taa'), { verdict: 'broken', why: message })
  }
  assert.equal(verdict({}, 'taa').verdict, 'broken')
})

test('a run without a picture can be judged by its error, and only by that', () => {
  const report = run('contact')
  assert.match(verdict(report, 'contact', { difference: null }).why, /no picture/)
  report.value.state.error = 'Internal: textureLoad'
  assert.equal(verdict(report, 'contact', { difference: null }).why, 'Internal: textureLoad')
})

test('a run on another bundle proves nothing about this one', () => {
  assert.match(verdict(run('taa'), 'taa', { bundle: 'gpu' }).why, /ran on gl instead of gpu/)
})

test('cascades are counted in the renderer', () => {
  assert.equal(verdict(run('shadows:4'), 'shadows:4').verdict, 'works')
  assert.deepEqual(verdict(run('shadows:4', { cut: 1, log: [ONE_CASCADE] }), 'shadows:4'),
    { verdict: 'not available', why: `1 of 4 cascades. ${ONE_CASCADE} Asking for it anyway changes 20.0 % of the picture` })
  assert.equal(verdict(run('shadows:4', { cut: 3 }), 'shadows:4').verdict, 'broken')
})

test('a tier works only when all of its effects are drawn together', () => {
  const fx = 'shadows:3,taa,bloom,ssao'
  assert.equal(verdict(run(fx), fx, { tier: true }).verdict, 'works')
  const without = run(fx, { inactive: ['ssao'], log: [NO_SSAO] })
  assert.deepEqual(verdict(without, fx, { tier: true }), { verdict: 'not available', why: `without ssao: ${NO_SSAO}` })
  const silent = run(fx, { inactive: ['ssao', 'taa'], log: [NO_SSAO] })
  assert.deepEqual(verdict(silent, fx, { tier: true }), { verdict: 'broken', why: 'the renderer does not draw taa and the engine gives no reason' })
  without.value.state.error = 'Validation: x'
  assert.deepEqual(verdict(without, fx, { tier: true }), { verdict: 'broken', why: 'Validation: x' }, 'a harmless refusal does not excuse the error')
})

test('every effect of the brief has a configuration and a picture to compare it with', () => {
  assert.deepEqual([...EFFECTS].sort(), ['atmosphere', 'bloom', 'contact', 'fog', 'fxaa', 'hdr', 'shadows', 'smaa', 'ssao', 'taa', 'volumetric'])
  const entries = Object.entries(CONFIGURATIONS)
  for (const effect of EFFECTS) assert.ok(entries.some(([, entry]) => String(entry.judges) === effect), effect)
  for (const cascades of [1, 2, 3, 4]) assert.equal(entries.filter(([, { fx, judges }]) => fx === `shadows:${cascades}` && judges).length, 1)
  const seen = []
  for (const [name, { fx, base, judges }] of entries) {
    const { effects } = readList(fx)
    if (base) assert.ok(seen.includes(base), `${name} is compared with a picture taken before it`)
    if (judges?.length === 1 && base !== 'none' && judges[0] !== 'shadows') {
      assert.deepEqual(effects.filter(effect => !readList(CONFIGURATIONS[base].fx).effects.includes(effect)), judges, `${name} differs from ${base} by its effect`)
    }
    if (judges?.length > 1) assert.deepEqual(judges, effects, `${name} is judged as a whole`)
    seen.push(name)
  }
})

test('the tiers of the plan are there, and tier 1 also with the single cascade of WebGL2', () => {
  const fx = name => CONFIGURATIONS[name].fx
  assert.equal(fx('tier-0'), 'shadows:1,fxaa,fog')
  assert.equal(fx('tier-1'), 'shadows:2,hdr,fxaa,bloom,fog')
  assert.equal(fx('tier-1-one-cascade'), 'shadows:1,hdr,fxaa,bloom,fog')
  assert.equal(readList(fx('tier-2')).cascades, 3)
  assert.equal(readList(fx('tier-3')).cascades, 4)
  assert.deepEqual(readList(fx('tier-3')).effects, EFFECTS.filter(effect => !['fxaa', 'smaa'].includes(effect)), 'everything on, with one kind of anti-aliasing')
})
