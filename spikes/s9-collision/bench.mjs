// The numbers of spike S9 in one command: builds the benchmark, runs it natively and in Chrome, and writes bench.json.
// REPORT.md explains the fields. Exit code 0 only when both targets delivered every case and repeat their own states.
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, readlinkSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { cpus, homedir, loadavg, release, totalmem } from 'node:os'
import { delimiter, extname, join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { parseArgs } from 'node:util'

const HELP = `node spikes/s9-collision/bench.mjs [options]
  --out <dir>    folder for bench.json and the raw output of both runs (default artifacts/M0/s9-collision)
  --skip-build   time the programs of the last build
  --help`

const { values: options } = parseArgs({
  options: {
    out: { type: 'string', default: 'artifacts/M0/s9-collision' }, 'skip-build': { type: 'boolean', default: false },
    help: { type: 'boolean', default: false },
  },
})
if (options.help) {
  console.log(HELP)
  process.exit(0)
}

const ROOT = resolve(import.meta.dirname, '../..')
const SITE = join(ROOT, 'dist/spikes/s9-collision')
const LOCK = join(ROOT, 'target/browser.lock')
const NATIVE = join(ROOT, 'target/release/spike-s9-collision')
const PACKAGE = 'spike-s9-collision'
const HEAVY = 'load_hero_10_enemies_camera'
const HEAVY_GOAL_US = 1000
const out = resolve(ROOT, options.out)
process.env.PATH = join(homedir(), '.cargo/bin') + delimiter + process.env.PATH

if (!options['skip-build']) {
  await run('cargo', ['build', '--release', '-p', PACKAGE])
  await run('cargo', ['xtask', 'build-web', '-p', PACKAGE, '--backend', 'gl', '--out', 'dist/spikes/s9-collision'])
}
copyFileSync(join(import.meta.dirname, 'web/index.html'), join(SITE, 'index.html'))
mkdirSync(out, { recursive: true })

const { before, native, repeated, chrome, after } = await locked(async () => ({
  before: await quietMoment(),
  native: JSON.parse(await run(NATIVE, [], join(out, 'native.json'))),
  repeated: JSON.parse(await run(NATIVE, ['--hashes'])),
  chrome: await runInChrome(),
  after: await lookAround(),
}))
const wasm = chrome.value
const conditions = {
  on_ac: read('/sys/class/power_supply/AC/online') === '1', other_agents: before.disturbed || after.disturbed,
  date: new Date().toISOString(), before, after,
}

const runs = [['native', native], ['chrome-wasm', wasm]].flatMap(([target, result]) =>
  result.runs.map(({ name, config, ...numbers }) => ({ name, target, config, ...numbers })))
const states = Object.keys(native.hashes).map(name => [name, { native: native.hashes[name], 'chrome-wasm': wasm.hashes[name] }])
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b)
const report = {
  machine: {
    cpu: cpus()[0].model, threads: cpus().length, memory_gb: Math.round(totalmem() / 2 ** 30), kernel: release(),
    browser: chrome.browser,
  },
  conditions,
  clock_us: { native: 0.001, 'chrome-wasm': wasm.clock_us },
  percentiles: 'nearest rank over blocks; the value of a block is its mean per step, see config.block_steps',
  runs,
  memory_bytes: { native: native.memory_bytes, 'chrome-wasm': wasm.memory_bytes },
  determinism: {
    native_repeats: equal(native.hashes, repeated.hashes),
    wasm_repeats: equal(wasm.hashes, wasm.hashes_again),
    native_equals_wasm: equal(native.hashes, wasm.hashes),
    states: Object.fromEntries(states),
  },
}
writeFileSync(join(out, 'bench.json'), `${JSON.stringify(report, rounded, 2)}\n`)

for (const { name, target, avg_us, p50_us, p99_us, max_us } of report.runs) {
  const numbers = [avg_us, p50_us, p99_us, max_us].map(value => value.toFixed(2).padStart(9)).join('')
  console.log(`${name.padEnd(36)}${target.padEnd(12)}${numbers}`)
}
const heavy = report.runs.find(({ name, target }) => name === HEAVY && target === 'chrome-wasm')
console.log(`average, p50, p99 and longest in microseconds; other work on the machine: ${conditions.other_agents ? 'yes, indicative only' : 'no'}`)
const share = value => `${(value / HEAVY_GOAL_US * 100).toFixed(1)} %`
console.log(`${HEAVY} in WebAssembly takes ${share(heavy.avg_us)} of the goal of 1 ms on average, ${share(heavy.p99_us)} at p99`)
console.log(`same states: ${Object.entries(report.determinism).filter(([, value]) => typeof value === 'boolean').map(([name, value]) => `${name} ${value}`).join(', ')}`)

const complaints = [
  wasm.runs.length === native.runs.length || 'the browser did not run every case',
  report.runs.every(run => [run.avg_us, run.p50_us, run.p99_us, run.max_us].every(Number.isFinite)) || 'a number is missing',
  report.determinism.native_repeats || 'two native runs end in different states',
  report.determinism.wasm_repeats || 'two runs in the browser end in different states',
  wasm.clock_us <= 10 || `the clock of the browser has steps of ${wasm.clock_us} microseconds, too coarse for single steps`,
].filter(complaint => complaint !== true)
for (const complaint of complaints) console.error(`FAILED: ${complaint}`)
console.log(`written: ${join(out, 'bench.json')}`)
process.exit(complaints.length ? 1 : 0)

function rounded(_, value) {
  return typeof value === 'number' ? Number(value.toFixed(3)) : value
}

/** Runs a program to its end and returns what it printed. Its messages go to the terminal. */
async function run(program, parameters, copy) {
  const child = spawn(program, parameters, { cwd: ROOT, stdio: ['ignore', 'pipe', 'inherit'] })
  let printed = ''
  child.stdout.setEncoding('utf8').on('data', text => { printed += text })
  const [code] = await once(child, 'close')
  if (copy) writeFileSync(copy, printed)
  if (code !== 0) throw new Error(`${program} ${parameters.join(' ')} ended with ${code}\n${printed.slice(-2000)}`)
  return printed
}

/** Holds the lock that all agents share while `work` runs, unless this program was itself started under it. */
async function locked(work) {
  const inherited = readdirSync('/proc/self/fd').some(descriptor => {
    try {
      return readlinkSync(`/proc/self/fd/${descriptor}`) === LOCK
    } catch {
      return false
    }
  })
  if (inherited) return work()
  console.log('waiting for target/browser.lock')
  const holder = spawn('flock', [LOCK, 'sh', '-c', 'echo locked; read _'], { stdio: ['pipe', 'pipe', 'inherit'] })
  await once(holder.stdout, 'data')
  try {
    return await work()
  } finally {
    holder.stdin.end()
  }
}

function read(path) {
  return existsSync(path) ? readFileSync(path, 'utf8').trim() : null
}

/** Who else uses the machine, watched for one second while nothing of this benchmark runs. */
async function lookAround() {
  const ticks = () => {
    const [user, nice, system, idle, wait, ...rest] = read('/proc/stat').split('\n')[0].split(/\s+/).slice(1).map(Number)
    const busy = user + nice + system + rest[0] + rest[1]
    return { busy, all: busy + idle + wait }
  }
  const start = ticks()
  await sleep(1000)
  const end = ticks()
  const busy = (end.busy - start.busy) / (end.all - start.all) * 100
  const names = readdirSync('/proc').filter(name => /^\d+$/.test(name)).map(name => {
    try {
      return readFileSync(`/proc/${name}/comm`, 'utf8').trim()
    } catch {
      return ''
    }
  })
  const compilers = names.filter(name => /^(rustc|cargo|wasm-opt|rust-lld)$/.test(name)).length
  return { disturbed: compilers > 0 || busy > 10, cpu_busy_percent: busy, compilers_running: compilers, load_average: loadavg() }
}

/**
 * Nobody else opens a browser while this program has the lock, so others rarely disturb for long. Gives up after 30 s: with the
 * slowest measurements seen so far, the lock is then held for less than two minutes.
 */
async function quietMoment() {
  const latest = Date.now() + 30_000
  for (;;) {
    const seen = await lookAround()
    if (!seen.disturbed || Date.now() > latest) return seen
  }
}

/** Opens the page in the installed Chrome and returns the report of run-page.mjs with the page's result as `value`. */
async function runInChrome() {
  const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.wasm': 'application/wasm' }
  const files = ['index.html', `gl/${PACKAGE}.js`, `gl/${PACKAGE}_bg.wasm`]
  const server = createServer((request, response) => {
    const path = new URL(request.url, 'http://localhost').pathname.slice(1) || 'index.html'
    if (!files.includes(path)) return response.writeHead(404).end()
    // The headers of the real server (plan 6.6). An isolated page has a clock with steps of 5 microseconds instead of 100.
    response.writeHead(200, {
      'content-type': types[extname(path)], 'cache-control': 'no-store', 'cross-origin-opener-policy': 'same-origin',
      'cross-origin-embedder-policy': 'require-corp',
    }).end(readFileSync(join(SITE, path)))
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  try {
    const printed = await run(process.execPath, [
      join(ROOT, 'e2e/tools/run-page.mjs'), '--url', `http://localhost:${server.address().port}/?bench`,
      '--wait', 'window.__thespade?.benchResult', '--eval', 'window.__thespade.benchResult', '--timeout', '90000',
      '--shot', join(out, 'page.png'),
    ], join(out, 'chrome.json'))
    const report = JSON.parse(printed)
    if (!report.value?.runs) throw new Error(`the page has no result: ${JSON.stringify(report.value)}`)
    return report
  } finally {
    server.close()
  }
}
