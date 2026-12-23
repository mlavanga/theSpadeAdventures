// Opens one page in a real browser with e2e/tools/run-page.mjs, or runs the native program. Every run holds the lock that all
// agents share, because windows take focus, processor and GPU from each other.
import { execFile } from 'node:child_process'
import { readFileSync, readdirSync } from 'node:fs'
import { cpus, loadavg } from 'node:os'
import { join, resolve } from 'node:path'

export const ROOT = resolve(import.meta.dirname, '../../..')
export const SITE = join(ROOT, 'dist/spikes/s1-web')
const LOCK = join(ROOT, 'target/browser.lock')
const RUN_PAGE = join(ROOT, 'e2e/tools/run-page.mjs')
/** Seconds after which a run is ended. The time spent waiting for the lock does not count. */
const LONGEST_RUN = 110

/** Switches that give Chrome on this laptop a WebGPU adapter on the real GPU. For tests only; players never need them. */
export const WEBGPU_SWITCHES = ['--enable-unsafe-webgpu', '--enable-features=Vulkan']

/** True once the game has drawn enough frames for every check. */
const DRAWN = 'window.__thespade?.ready && window.__thespade.state().frames >= 60'

/**
 * True once a run is decided, for better or worse, so that the page can always be asked for its state. A gpu bundle that
 * fails is not the end, because the page then starts over on gl.
 */
const DECIDED = `(() => {
  if (${DRAWN}) return true
  const { error, boot } = window.__thespade?.state() ?? {}
  return Boolean((error || boot?.failure) && boot.choice.bundle === 'gl') || performance.now() > 40_000
})()`

const LOOK = `(box => ({
  url: location.href,
  loading: !document.getElementById('loading').hidden,
  messages: [...document.querySelectorAll('[id^="message-"]')].filter(panel => panel.checkVisibility())
    .map(panel => ({ name: panel.id.replace('message-', ''), text: panel.innerText.trim(), box: box(panel.getBoundingClientRect()) })),
  state: window.__thespade.state(),
}))(({ left, top, right, bottom }) => ({ left, top, right, bottom }))`

/** The same, after pressing the button "play anyway" of the software message. `messages` are those from before. */
export const LOOK_AFTER_CONTINUE = `(async () => {
  const { messages } = ${LOOK}
  document.querySelector('[data-action="continue"]').click()
  while (!(${DRAWN})) await new Promise(requestAnimationFrame)
  const after = ${LOOK}
  return { ...after, messages, messagesAfterwards: after.messages }
})()`

function locked(command, options = [], environment = {}) {
  const started = Date.now()
  return new Promise(done => {
    execFile('flock', [LOCK, 'timeout', String(LONGEST_RUN), command, ...options], {
      maxBuffer: 64 * 1024 * 1024, env: { ...process.env, ...environment },
    }, (error, stdout, stderr) => done({
      code: error ? (error.code ?? 1) : 0, stdout, stderr, secondsWithQueue: (Date.now() - started) / 1000,
    }))
  })
}

/** @returns the report of run-page.mjs; `value` is what LOOK saw */
export async function openPage({ url, browser = 'chrome', wait = DECIDED, evaluate = LOOK, shot, fullscreen, switches = [], timeoutMs = 45_000 }) {
  const options = [
    RUN_PAGE, '--url', url, '--browser', browser, '--wait', wait, '--eval', evaluate, '--timeout', String(timeoutMs),
    ...(shot ? ['--shot', shot] : []), ...(fullscreen ? ['--fullscreen'] : []), ...switches.map(name => `--flag=${name}`),
  ]
  const { stdout, stderr, secondsWithQueue } = await locked(process.execPath, options)
  try {
    return { ...JSON.parse(stdout), secondsWithQueue }
  } catch {
    return { errors: [], console: [], secondsWithQueue, failure: `run-page.mjs gave no report: ${(stderr || stdout).slice(-600)}` }
  }
}

export const runNative = (program, options) => locked(program, options, { NO_COLOR: '1' })

/** What else was going on, for every report: all numbers taken while others work are only indicative. */
export function conditions() {
  const read = path => {
    try {
      return readFileSync(path, 'utf8').trim()
    } catch {
      return null
    }
  }
  const battery = readdirSync('/sys/class/power_supply').find(name => name.startsWith('BAT'))
  const processes = readdirSync('/proc').filter(name => /^\d+$/.test(name)).map(name => read(`/proc/${name}/comm`))
  const compilers = processes.filter(name => /^(rustc|cargo|wasm-opt)/.test(name ?? '')).length
  return {
    date: new Date().toISOString(),
    acOnline: read('/sys/class/power_supply/AC/online') === '1',
    // "Discharging" with the mains on means that the charger does not keep up, which can slow the processor down.
    battery: battery ? read(`/sys/class/power_supply/${battery}/status`) : null,
    processor: cpus()[0].model,
    kernel: read('/proc/sys/kernel/osrelease'),
    loadAverage: loadavg().map(value => Number(value.toFixed(2))),
    compilersRunning: compilers,
  }
}
