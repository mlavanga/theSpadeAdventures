import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  CHROME, NATIVE, countingProblems, countingRuns, drawsOf, internalSize, medianOf, problems, timingRuns, verdict,
} from '../lib/matrix.mjs'

const all = timingRuns()
const has = (target, cap, wanted) => all.some(run =>
  run.target === target && run.cap === cap && Object.entries(wanted).every(([name, value]) => run.switches[name] === value))

test('the matrix covers the brief', () => {
  for (const cap of ['vsync', 'uncapped']) {
    for (const look of ['stock', 'lean']) {
      for (const target of [CHROME, NATIVE]) {
        for (const scale of [1, 0.8, 0.67]) assert.ok(has(target, cap, { look, scale }), `${target} ${cap} ${look} ${scale}`)
      }
      assert.ok(has(NATIVE, cap, { look, scale: 0.833 }))
    }
  }
  for (const effect of [{ shadow: 0 }, { aa: 'fxaa' }, { bloom: 1 }]) {
    assert.ok(has(CHROME, 'uncapped', { look: 'lean', scale: 0.67, ...effect }))
  }
  for (const scaler of ['override', 'image']) {
    for (const aa of ['none', 'fxaa']) {
      for (const cap of ['vsync', 'uncapped']) assert.ok(has(CHROME, cap, { look: 'lean', scale: 0.67, scaler, aa }))
    }
  }
})

test('runs about the main thread are paced, because without a cap it waits for the GPU', () => {
  for (const share of [0, 0.5]) assert.ok(has(CHROME, 'vsync', { share, look: 'lean', scale: 0.67 }))
})

test('stock also gets the cheap shadow filter of lean, so that the filter does not decide the comparison', () => {
  assert.ok(has(CHROME, 'uncapped', { look: 'stock', scale: 0.67, filter: 'hw' }))
  assert.ok(countingRuns(all).every(({ switches }) => !('filter' in switches)))
})

test('names are unique and tell the runs apart', () => {
  const names = [...all, ...countingRuns(all)].map(({ name }) => name)
  assert.equal(new Set(names).size, names.length)
})

test('recording time leaves room for start and warm-up within 20 minutes', () => {
  const total = runs => [...runs, ...countingRuns(runs)].reduce((sum, { seconds }) => sum + seconds + 9, 0)
  assert.ok(total(all) < 20 * 60, `${total(all)} s`)
  assert.ok(total(timingRuns({ quick: true })) < 120)
})

test('a quick run has both targets and a counting run, and leaves the names of the matrix alone', () => {
  const quick = timingRuns({ quick: true })
  assert.ok([...quick, ...countingRuns(quick)].every(({ name }) => name.startsWith('quick ')))
  assert.deepEqual(new Set(quick.map(({ target }) => target)), new Set([CHROME, NATIVE]))
  assert.equal(countingRuns(quick).length, 1)
})

test('every Chrome run finds its counting run, and the first one is the main configuration', () => {
  const counting = countingRuns(all)
  assert.deepEqual([counting[0].switches.look, counting[0].switches.scale, counting[0].seconds], ['lean', 0.67, 15])
  assert.ok(counting.every(({ switches }) => switches.count === 1 && !('sweep' in switches)))
  const visible = { draws: { avg: 390 }, triangles: { avg: 580_000 } }
  const records = counting.map(run => ({ ...run, draws: { avg: 397 }, triangles: { avg: 580_700 }, visible }))
  for (const run of all) {
    const seen = { draws: { avg: 380 }, triangles: { avg: 570_000 } }
    const expected = run.target === CHROME ? { draws: 387, triangles: 570_700 } : { draws: 380, triangles: 570_000 }
    assert.deepEqual(drawsOf(run, seen, records), expected, run.name)
  }
})

test('internal sizes are those of the brief', () => {
  assert.deepEqual([1, 0.833, 0.8, 0.67].map(scale => internalSize(scale)), [[1920, 1080], [1600, 900], [1536, 864], [1286, 724]])
})

test('worthless runs are found', () => {
  const run = { target: CHROME, switches: { scale: 0.67 } }
  const good = {
    window_px: [1920, 1080], internal_px: [1286, 724], frames: 900, backend: 'gl',
    adapter: 'ANGLE (Intel, Mesa Intel(R) UHD Graphics (CML GT2), OpenGL ES 3.2)',
  }
  assert.deepEqual(problems(run, good), [])
  const bad = {
    window_px: [1920, 1081], internal_px: [1920, 1080], frames: 0, backend: 'vulkan', adapter: 'ANGLE (Google, SwiftShader)',
  }
  for (const [name, value] of Object.entries(bad)) assert.equal(problems(run, { ...good, [name]: value }).length, 1, name)
  // A sweep changes the size all the time.
  assert.deepEqual(problems({ target: CHROME, switches: { scale: 0.67, sweep: 1 } }, { ...good, internal_px: [1440, 810] }), [])
})

test('the load of the benchmark camera is checked', () => {
  const good = {
    draws: { min: 392, avg: 405, max: 420 }, triangles: { min: 555_000, avg: 590_000, max: 603_000 }, shadow_passes: 1,
    foliage_layers: 2,
  }
  assert.deepEqual(countingProblems(good), [])
  assert.equal(countingProblems({ ...good, draws: { min: 300, max: 420 } }).length, 1)
  assert.equal(countingProblems({ ...good, triangles: { min: 555_000, max: 700_000 } }).length, 1)
  assert.equal(countingProblems({ ...good, shadow_passes: 0 }).length, 1)
  assert.equal(countingProblems({ ...good, foliage_layers: 1 }).length, 1)
})

test('budgets of plan 6.9', () => {
  const smooth = { avg_ms: 16.67, p95_ms: 17, p99_ms: 18, max_ms: 30, main_thread_ms: 9 }
  const [chrome, native, free] = [[CHROME, 'vsync'], [NATIVE, 'vsync'], [NATIVE, 'uncapped']].map(([target, cap]) => ({ target, cap }))
  assert.deepEqual(verdict(chrome, smooth), { holds: true, missed: [] })
  assert.deepEqual(verdict(chrome, { ...smooth, avg_ms: 18.1 }).holds, true)
  assert.deepEqual(verdict(chrome, { ...smooth, avg_ms: 18.3, p95_ms: 23, max_ms: 140 }).missed, ['fps', 'p95_ms', 'max_ms'])
  // One late frame in 15 seconds is no missed budget at the pace of a 60 Hz screen, but without a cap 60 means 60.
  assert.deepEqual(verdict(native, { ...smooth, avg_ms: 16.69 }), { holds: true, missed: [] })
  assert.deepEqual(verdict(native, { ...smooth, avg_ms: 17 }).missed, ['fps'])
  assert.deepEqual(verdict(free, { ...smooth, avg_ms: 16.6 }).holds, true)
  assert.deepEqual(verdict(free, { ...smooth, avg_ms: 16.69 }).missed, ['fps'])
  // Without a cap Chrome queues frames, so its percentiles say nothing about the budget.
  assert.equal(verdict({ target: CHROME, cap: 'uncapped' }, smooth), null)
})

test('repeats of a run become one record of medians, which also tells how far they lie apart', () => {
  const record = (avg_ms, gpu_ms, passes, other_cpu_cores) => ({
    name: 'run', window_px: [1920, 1080], avg_ms, gpu_ms, main_thread_ms: 8, gpu_passes_ms: passes, config: { look: 'lean' },
    conditions: { on_ac: true, other_cpu_cores, gpu_mhz: 800 },
  })
  const repeats = [
    record(12, 11, { shadow: 2, main: 6 }, 0.1), record(10, 9, { shadow: 1, main: 5 }, 0.4), record(11, 13, { main: 7 }, 0.2),
  ]
  const { spread, ...median } = medianOf(repeats)
  // A pass that is missing once took no time then.
  assert.deepEqual(median, record(11, 11, { shadow: 1, main: 6 }, 0.2))
  assert.deepEqual(spread, { repeats: 3, avg_ms: [10, 12], main_thread_ms: [8, 8], gpu_ms: [9, 13], other_cpu_cores: [0.1, 0.4] })
  assert.equal(medianOf([record(12, null, null, 0), record(11, null, null, 0)]).gpu_ms, null)
  assert.equal(medianOf([record(12, 11, null, 0), record(11, 10, null, 0)]).avg_ms, 11.5)
  assert.deepEqual(medianOf([repeats[0]]), repeats[0])
})
