// The benchmark of spike S2, in Chrome and natively, with one command.
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { build, runInChrome, runNative, takeLock } from './lib/launch.mjs'
import { isOnAc, machine, waitForCalm, watch } from './lib/machine.mjs'
import {
  CHROME, NATIVE, UNCAPPED_FLAGS, countingProblems, countingRuns, drawsOf, medianOf, problems, timingRuns, verdict,
} from './lib/matrix.mjs'

const HELP = `node spikes/s2-forest/bench.mjs [options]
  --out <dir>      folder for bench.json (default artifacts/M0/s2-forest)
  --quick          one Chrome run and one native run, added to what bench.json holds
  --only <text>    only the run with this name, or else all whose names contain the text; new results replace older ones
  --noisy <cores>  only runs of bench.json during which other programs kept more cores busy; the calmer result stays
  --repeat <n>     make every run n times, in rounds, and keep the medians (default 1)
  --max-load <c>   try again, up to five times, while other programs keep more than c cores busy during a run
  --no-build       use the page and the binary as they are
  --calm <s>       wait up to this long before a run while other programs keep the machine busy (default 5)
  --list           show the names of the runs
  --table          show the results in bench.json as a table
The whole matrix starts a new bench.json and keeps the old one under its date.
Exit code 0 only when every run gave usable numbers. Missing a budget is a result, not an error.`

const { values: opt } = parseArgs({
  options: {
    out: { type: 'string', default: 'artifacts/M0/s2-forest' }, quick: { type: 'boolean', default: false },
    only: { type: 'string' }, noisy: { type: 'string' }, repeat: { type: 'string', default: '1' },
    'max-load': { type: 'string', default: 'Infinity' },
    'no-build': { type: 'boolean', default: false }, calm: { type: 'string', default: '5' },
    list: { type: 'boolean', default: false }, table: { type: 'boolean', default: false }, help: { type: 'boolean', default: false },
  },
})

const file = join(resolve(opt.out), 'bench.json')
const WARMUP = 4
const host = machine()
const isWhole = !opt.quick && !opt.only && !opt.noisy
const all = timingRuns(opt)
const isNamed = all.some(({ name }) => name === opt.only) ? ({ name }) => name === opt.only : ({ name }) => name.includes(opt.only ?? '')
/** CPU cores that other programs used during the older version of each run. */
const loads = new Map(stored().runs.map(({ name, conditions }) => [name, conditions.other_cpu_cores]))
const isCalm = ({ name }) => loads.get(name) <= Number(opt.noisy)
const timing = all.filter(run => isNamed(run) && !(opt.noisy && isCalm(run)))
const counting = countingRuns(timing)
/** Seconds spent waiting for windows of other agents. */
let queued = 0

if (opt.help) console.log(HELP)
else if (opt.list) for (const { name, seconds } of [...counting, ...timing]) console.log(`${String(seconds).padStart(3)} s  ${name}`)
else if (opt.table) printTable(JSON.parse(readFileSync(file, 'utf8')))
else process.exitCode = await bench()

async function bench() {
  if (!opt['no-build']) await build()
  const start = Date.now()
  const failures = []
  if (isWhole) archive()

  // A single run can use the stored counts.
  const isCounted = ({ key }) => stored().counting.some(record => record.key === key)
  const uncounted = opt.only || opt.noisy ? counting.filter(run => !isCounted(run)) : counting
  for (const run of uncounted) {
    const record = await attempt(run, failures, result => ({
      key: run.key, scene_hash: result.scene_hash, seconds: run.seconds, window_px: result.window_px, internal_px: result.internal_px,
      draws: result.recorder.draws, triangles: result.recorder.triangles, visible: result.visible,
      passes: result.recorder.passes_of_last_frame,
      shadow_passes: result.recorder.passes_of_last_frame.filter(({ pass }) => pass.startsWith('shadow')).length,
      foliage_layers: result.counts.layer_draws.slice(3).filter(draws => draws > 0).length, layer_draws: result.counts.layer_draws,
    }), record => (record.seconds >= 10 ? countingProblems(record) : []))
    if (record) put('counting', record)
  }
  // In rounds, because the laptop warms up and other programs come and go.
  const rounds = Array.from({ length: Number(opt.repeat) }, () => timing).flat()
  const repeats = new Map(timing.map(({ name }) => [name, []]))
  const isDisturbed = ({ conditions }) => conditions.other_cpu_cores > Number(opt['max-load'])
  for (const run of rounds) {
    let record, tries = 0
    do record = await attempt(run, failures, result => timingRecord(run, result, stored().counting))
    while (record && isDisturbed(record) && ++tries < 5)
    if (!record) continue
    repeats.get(run.name).push(record)
    const median = medianOf(repeats.get(run.name))
    put('runs', { ...median, budget: verdict(run, median) })
  }

  printTable(stored())
  const minutes = seconds => (seconds / 60).toFixed(1)
  const spent = `${minutes((Date.now() - start) / 1000)} minutes, ${minutes(queued)} of them waiting for other windows`
  console.log(`\n${uncounted.length + rounds.length} runs in ${spent}; results in ${file}`)
  failures.forEach(failure => console.error(`FAILED ${failure}`))
  return failures.length ? 1 : 0
}

/** One run with the machine to itself, as far as that is possible. A failed run gets a second chance, which is recorded. */
async function attempt(run, failures, toRecord, check = () => []) {
  let reasons
  for (let attempts = 1; attempts <= 2; attempts++) {
    // Without the lock, so that nobody waits for a window that is not there yet.
    const waited_s = await waitForCalm(Number(opt.calm))
    const asked = Date.now()
    const unlock = await takeLock()
    const queued_s = (Date.now() - asked) / 1000
    queued += queued_s
    try {
      // The window before this one may still be closing.
      if (queued_s > 1) await waitForCalm(5)
      const watcher = watch()
      const result = await launch(run).finally(watcher.stop)
      const { name, target, cap } = run
      const conditions = { date: new Date().toISOString(), on_ac: isOnAc(), ...watcher.stop(), waited_s }
      const record = { name, target, cap, ...toRecord(result), conditions, attempts }
      reasons = [...problems(run, result), ...check(record)]
      if (reasons.length === 0) {
        console.log(line(record))
        return record
      }
    } catch (error) {
      reasons = [error.message]
    } finally {
      await unlock()
    }
    console.error(`${run.name}, attempt ${attempts}: ${reasons.join('; ')}`)
  }
  failures.push(`${run.name}: ${reasons.join('; ')}`)
  return null
}

function launch({ target, cap, switches, seconds }) {
  const limit = 45 + seconds
  const all = { ...switches, bench: seconds, warmup: switches.count ? 1 : WARMUP, vsync: cap === 'vsync' ? 1 : 0 }
  if (target === NATIVE) return runNative(all, { limit })
  return runInChrome(all, { limit, flags: cap === 'uncapped' ? UNCAPPED_FLAGS : [] })
}

function timingRecord(run, result, countingRecords) {
  const counts = drawsOf(run, result.visible, countingRecords.filter(({ scene_hash }) => scene_hash === result.scene_hash))
  if (counts.draws === null) throw new Error('bench.json holds no counts of this scene; run the whole matrix')
  const isChrome = run.target === CHROME
  const round = value => (typeof value === 'number' ? Number(value.toFixed(2)) : value ?? null)
  const passes = isChrome ? result.recorder.gpu_passes_ms : result.gpu_passes
  // A slash marks a part of a pass that is listed as a whole too.
  const whole = Object.entries(passes ?? {}).filter(([name]) => !name.includes('/'))
  return {
    adapter: result.adapter, window_px: result.window_px, internal_px: result.internal_px, config: result.config,
    seconds: round(result.seconds), frames: result.frames, avg_ms: round(result.avg_ms), p50_ms: round(result.p50_ms),
    p95_ms: round(result.p95_ms), p99_ms: round(result.p99_ms), max_ms: round(result.max_ms),
    // In Chrome everything inside requestAnimationFrame, rendering included. Natively the main schedule; another thread renders.
    main_thread_ms: round(isChrome ? result.recorder.main_thread_ms.avg : result.main_thread_ms),
    main_thread_p95_ms: round(isChrome ? result.recorder.main_thread_ms.p95 : result.main_thread_p95_ms),
    gpu_ms: whole.length ? round(whole.reduce((sum, [, value]) => sum + value, 0)) : null,
    gpu_passes_ms: whole.length ? Object.fromEntries(whole.map(([name, value]) => [name, round(value)])) : null,
    ...counts, scene_hash: result.scene_hash,
    driver: result.driver || null,
    ...(isChrome ? { browser: result.browser, renderer: result.renderer, wasm_memory_mb: result.wasm_memory_mb } : {}),
  }
}

/** Keeps older results under the date of their last run. */
function archive() {
  if (!existsSync(file)) return
  const { conditions } = JSON.parse(readFileSync(file, 'utf8'))
  renameSync(file, file.replace(/json$/, `${conditions.date.replaceAll(':', '-')}.json`))
}

/** The results so far, without runs that the matrix no longer has. */
function stored() {
  if (!existsSync(file)) return { runs: [], counting: [] }
  const timing = [...timingRuns(), ...timingRuns({ quick: true })]
  const names = new Set([...timing, ...countingRuns(timing), ...countingRuns(timingRuns({ quick: true }))].map(({ name }) => name))
  const { runs, counting } = JSON.parse(readFileSync(file, 'utf8'))
  return { runs: runs.filter(({ name }) => names.has(name)), counting: counting.filter(({ name }) => names.has(name)) }
}

/** Adds a result to the file at once, so that an interrupted matrix keeps what it has. */
function put(kind, record) {
  const report = stored()
  const list = report[kind]
  if (opt.noisy && loads.get(record.name) <= record.conditions.other_cpu_cores) return
  const at = list.findIndex(({ name }) => name === record.name)
  list.splice(at < 0 ? list.length : at, 1, record)
  save(report)
}

function save({ runs, counting }) {
  const all = [...counting, ...runs].map(({ conditions }) => conditions)
  const cores = all.map(({ other_cpu_cores }) => other_cpu_cores)
  const mean = values => Number((values.reduce((sum, value) => sum + value, 0) / values.length).toFixed(2))
  const conditions = {
    on_ac: all.every(({ on_ac }) => on_ac),
    // CPU cores that programs outside of this benchmark and the desktop kept busy during the runs.
    other_agents: cores.some(used => used > 0.5), other_cpu_cores: { avg: mean(cores), max: Math.max(...cores) },
    date: new Date().toISOString(),
  }
  mkdirSync(resolve(opt.out), { recursive: true })
  writeFileSync(`${file}.part`, `${JSON.stringify({ machine: host, conditions, counting, runs }, null, 2)}\n`)
  renameSync(`${file}.part`, file)
}

function line({ name, avg_ms, draws, triangles, conditions }) {
  const what = avg_ms === undefined
    ? `${draws.min} to ${draws.max} draws, ${triangles.min} to ${triangles.max} triangles`
    : `${avg_ms} ms on average`
  return `${name}: ${what} (others used ${conditions.other_cpu_cores} cores, GPU at ${conditions.gpu_mhz} MHz)`
}

function printTable({ runs }) {
  const cells = run => [
    run.name, run.internal_px.join('x'), (1000 / run.avg_ms).toFixed(1), run.avg_ms, run.p95_ms, run.p99_ms, run.max_ms,
    run.main_thread_ms, run.gpu_ms ?? '', run.budget ? (run.budget.holds ? 'holds' : `misses ${run.budget.missed.join(', ')}`) : '',
    run.conditions.other_cpu_cores, run.conditions.gpu_mhz,
  ]
  const head = ['Run', 'Internal', 'fps', 'avg', 'p95', 'p99', 'max', 'Main thread', 'GPU', 'Budget', 'Other cores', 'GPU MHz']
  console.log(`\n${[head, head.map(() => '---'), ...runs.map(cells)].map(row => `| ${row.join(' | ')} |`).join('\n')}`)
}
