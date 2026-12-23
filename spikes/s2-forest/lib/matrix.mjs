// What bench.mjs runs, and what a run has to look like to count.

export const CHROME = 'chrome-webgl2'
export const NATIVE = 'native-vulkan'
export const SCREEN = [1920, 1080]
/** Chrome draws as fast as it can, not at the pace of the screen. */
export const UNCAPPED_FLAGS = ['--disable-frame-rate-limit', '--disable-gpu-vsync']

/** Budgets of plan 6.9 for the two targets, in frames per second and milliseconds. */
export const BUDGET = {
  [CHROME]: { fps: 55, p95_ms: 22, p99_ms: 33, max_ms: 100, main_thread_ms: 10 },
  [NATIVE]: { fps: 60 },
}

const LOOKS = ['stock', 'lean']
const SCALES = [1, 0.8, 0.67]
/** The main configuration; names of runs tell only what differs from it. */
const BASE = { look: 'lean', scale: 0.67, scaler: 'override', shadow: 1, aa: 'none', bloom: 0, ui: 1, gpu: 0 }

const run = (target, cap, switches, seconds = 15) => {
  const all = { ...BASE, ...switches }
  const isTold = ([name, value]) => !['look', 'scale'].includes(name) && value !== BASE[name]
  const changes = Object.entries(all).filter(isTold).map(pair => pair.join('='))
  const name = [target === CHROME ? 'chrome' : 'native', all.look, all.scale, cap, ...changes].join(' ')
  return { name, target, cap, switches: all, seconds }
}

/** Every timing run, in the order in which it is made. */
export function timingRuns({ quick = false } = {}) {
  if (quick) {
    const both = [run(CHROME, 'vsync', { look: 'lean', scale: 0.67 }, 10), run(NATIVE, 'vsync', { look: 'lean', scale: 0.833 }, 10)]
    return both.map(each => ({ ...each, name: `quick ${each.name}` }))
  }
  const main = (cap, more) => LOOKS.flatMap(look => [
    ...SCALES.map(scale => run(CHROME, cap, { look, scale, ...more })),
    ...SCALES.map(scale => run(NATIVE, cap, { look, scale, ...more })),
    run(NATIVE, cap, { look, scale: 0.833, ...more }),
  ])
  // Without a cap the main thread can hide what the GPU does, so these runs time the GPU as well.
  const uncapped = (switches, target = CHROME) => run(target, 'uncapped', { gpu: 1, ...switches }, 10)
  const paced = switches => run(CHROME, 'vsync', switches, 10)
  return [
    ...main('vsync'),
    ...main('uncapped', { gpu: 1 }),
    // What timing the GPU costs.
    uncapped({ gpu: 0 }),
    // The standard material with the one shadow sample of the lean one instead of the engine's nine.
    uncapped({ look: 'stock', filter: 'hw' }),
    // What each effect costs.
    uncapped({ shadow: 0 }),
    uncapped({ aa: 'fxaa' }),
    uncapped({ bloom: 1 }),
    // The other scaler, alone and with the effects that depend on it.
    uncapped({ scaler: 'image' }),
    uncapped({ scaler: 'image', aa: 'fxaa' }),
    uncapped({ scaler: 'image', bloom: 1 }),
    uncapped({ scaler: 'image' }, NATIVE),
    // A scale that moves twice per second, as the resolution governor will do.
    paced({ sweep: 1 }),
    paced({ sweep: 1, scaler: 'image' }),
    // Both scalers at the pace of the screen, which shows the work of the main thread. FXAA belongs to the plan's lowest tier.
    paced({ scaler: 'image' }),
    paced({ aa: 'fxaa' }),
    paced({ scaler: 'image', aa: 'fxaa' }),
    // Two things of the engine that decide the frame time: metadata per mesh, and the order of the draws.
    uncapped({ keep: 0 }),
    uncapped({ order: 'near' }),
    // What a draw call costs the main thread, and what is left without any. Without a cap it would wait for the GPU.
    paced({ share: 0.5 }),
    paced({ share: 0 }),
  ]
}

/** Switches that change what is drawn. Runs that agree in them share a counting run. */
const drawKey = ({ switches }) => {
  const { scale, scaler, shadow, aa, bloom, ui } = switches
  return JSON.stringify({ isScaled: scale < 1 || switches.sweep === 1, scaler, shadow, aa, bloom, ui })
}

export function countingRuns(timing) {
  const chrome = timing.filter(({ target }) => target === CHROME)
  const isMain = ({ switches }) => switches.look === BASE.look && switches.scale === BASE.scale
  const firsts = new Map()
  for (const each of [...chrome.filter(isMain), ...chrome]) if (!firsts.has(drawKey(each))) firsts.set(drawKey(each), each)
  return [...firsts].map(([key, { switches, name: first }], index) => {
    const { sweep, gpu, keep, order, share, filter, ...counted } = switches
    const { name, ...rest } = run(CHROME, 'vsync', { ...counted, count: 1 })
    // The first one covers the whole benchmark stretch, the others only add their passes.
    const prefix = first.startsWith('quick ') ? 'quick ' : ''
    return { name: prefix + name.replace(' vsync', ''), ...rest, key, seconds: index === 0 ? 15 : 2 }
  })
}

/** Draw calls and triangles per frame of a timing run: the forest that this run saw plus the passes of the counting run. */
export function drawsOf(timing, visible, counting) {
  if (timing.target === NATIVE) {
    return { draws: Math.round(visible.draws.avg), triangles: Math.round(visible.triangles.avg) }
  }
  const counted = counting.find(({ key }) => key === drawKey(timing))
  if (!counted) return { draws: null, triangles: null }
  const passes = quantity => counted[quantity].avg - counted.visible[quantity].avg
  return {
    draws: Math.round(visible.draws.avg + passes('draws')),
    triangles: Math.round(visible.triangles.avg + passes('triangles')),
  }
}

const isObject = value => value !== null && typeof value === 'object' && !Array.isArray(value)
const middle = values => {
  const sorted = [...values].sort((a, b) => a - b)
  return (sorted[(sorted.length - 1) >> 1] + sorted[sorted.length >> 1]) / 2
}

/** Medians of all numbers in objects of the same form, whatever else they hold from the last one. */
function medians(all) {
  const found = {}
  for (const name of new Set(all.flatMap(Object.keys))) {
    const values = all.map(one => one[name])
    if (values.some(isObject)) found[name] = medians(values.filter(isObject))
    else if (values.some(value => typeof value === 'number')) found[name] = Number(middle(values.map(value => value ?? 0)).toFixed(2))
    else found[name] = values.at(-1)
  }
  return found
}

/** One record for the repeats of a run: medians, and how far the repeats lie apart. */
export function medianOf(records) {
  if (records.length === 1) return records[0]
  const spread = { repeats: records.length }
  for (const name of ['avg_ms', 'main_thread_ms', 'gpu_ms', 'other_cpu_cores']) {
    const values = records.map(record => ({ ...record.conditions, ...record })[name])
    if (!values.includes(null)) spread[name] = [Math.min(...values), Math.max(...values)]
  }
  return { ...medians(records), spread }
}

/** The size of the 3D image, rounded to even numbers as in src/config.rs. */
export const internalSize = (scale, [width, height] = SCREEN) =>
  scale >= 1 ? [width, height] : [width, height].map(size => Math.round((size * scale) / 2) * 2)

/** Everything that makes a run worthless, as readable sentences. */
export function problems({ target, switches }, result) {
  const found = []
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
  if (!same(result.window_px, SCREEN)) found.push(`the window has ${result.window_px?.join('x')} pixels`)
  if (!switches.sweep && !same(result.internal_px, internalSize(switches.scale))) {
    found.push(`the 3D image has ${result.internal_px?.join('x')} pixels, not ${internalSize(switches.scale).join('x')}`)
  }
  if (!/intel/i.test(result.adapter) || /swiftshader|llvmpipe|software|basic render/i.test(result.adapter)) {
    found.push(`wrong adapter ${result.adapter}`)
  }
  const backend = target === CHROME ? 'gl' : 'vulkan'
  if (result.backend !== backend) found.push(`the backend is ${result.backend}, not ${backend}`)
  if (!(result.frames > 0)) found.push('no frames were recorded')
  return found
}

/** The load the brief asks for, checked on the counting run of the benchmark camera. */
export function countingProblems(result) {
  const found = []
  const within = (name, { min, max }, low, high) => {
    if (min < low || max > high) found.push(`${name} ${Math.round(min)} to ${Math.round(max)}, not within ${low} to ${high}`)
  }
  within('draw calls', result.draws, 360, 440)
  within('triangles', result.triangles, 540_000, 660_000)
  if (result.shadow_passes !== 1) found.push(`${result.shadow_passes} shadow passes instead of one cascade`)
  if (result.foliage_layers !== 2) found.push(`${result.foliage_layers} foliage layers instead of two`)
  return found
}

/**
 * Compares a run with the budget. Chrome queues frames when nothing paces it, so its uncapped runs have no verdict. At the
 * pace of the screen no average can exceed the 60 Hz, so there one lost refresh in a hundred is allowed.
 */
export function verdict({ target, cap }, record) {
  if (target === CHROME && cap === 'uncapped') return null
  const { fps, ...limits } = BUDGET[target]
  const needed = cap === 'vsync' ? Math.min(fps, 0.99 * 60) : fps
  const missed = Object.keys(limits).filter(name => record[name] > limits[name])
  if (1000 / record.avg_ms < needed) missed.unshift('fps')
  return { holds: missed.length === 0, missed }
}
