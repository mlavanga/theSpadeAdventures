// Drives the page in real browsers and writes one named result per check to verify.json.
//   node spikes/s3-input/verify.mjs [--out <folder>] [--browser chrome|brave|firefox]...
// Exit code 0 when no check failed. Checks that a driver cannot perform are listed as not-tested.
// The checks need the focus of the desktop, up to two minutes for each browser. They wait until nobody uses the computer.
// A run in which somebody or something takes the focus says nothing about the page; it is thrown away and repeated.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, readlinkSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { ROOT, serve } from './serve.mjs'
import { Disturbed, runChecks } from './verify/checks.mjs'
import { quietDesktop } from './verify/desktop.mjs'

const { values: options } = parseArgs({
  options: {
    out: { type: 'string', default: 'artifacts/M0/s3-input' },
    browser: { type: 'string', multiple: true, default: ['chrome', 'brave', 'firefox'] },
    /** Internal: runs the checks in this one browser, with the desktop already reserved */
    only: { type: 'string' },
  },
})
const out = resolve(ROOT, options.out)
const partOf = browser => join(out, `verify-${browser}.json`)
const LOCK = join(ROOT, 'target/browser.lock')
const MINUTE = 60_000
/** Longest time for which one browser may occupy the desktop */
const LIMIT = 3 * MINUTE
/** From then on nobody waits for a quiet desktop any more, and a disturbed run is not repeated */
const PATIENCE_ENDS = Date.now() + 15 * MINUTE
/** If the page loses the focus this often, the page itself may be the reason */
const ATTEMPTS = 5

if (options.only) {
  writeFileSync(partOf(options.only), JSON.stringify(await runBrowser(options.only), null, 2))
  process.exit(0)
}

mkdirSync(out, { recursive: true })
const reports = []
for (const browser of options.browser) {
  const disturbances = []
  let report
  do {
    await quietDesktop(PATIENCE_ENDS, () => console.error(`${browser}: waiting until nobody uses the computer`))
    report = runAlone(browser)
    if (report.disturbed) {
      console.error(`${browser}: thrown away, ${report.disturbed}`)
      disturbances.push(report.disturbed)
    }
  } while (report.disturbed && disturbances.length < ATTEMPTS && Date.now() < PATIENCE_ENDS)
  reports.push({ browser, ...report, disturbances })
}

const count = status => reports.flatMap(report => report.checks ?? []).filter(check => check.status === status).length
const summary = { passed: count('passed'), failed: count('failed'), notTested: count('not-tested'), limitations: count('limitation') }
const ok = summary.failed === 0 && reports.every(report => !report.failure && !report.disturbed)
const result = {
  spike: 'S3 input capture', at: new Date().toISOString(), ok, summary,
  note: 'Times are indicative: other work may have been running on this computer.',
  // Everybody who reads this file must know what no machine has checked here
  onlyAPerson: 'The physical trackpad, mouse wheel and Escape key. Run: node spikes/s3-input/manual.mjs',
  reports,
}
writeFileSync(join(out, 'verify.json'), JSON.stringify(result, null, 2))
console.error(`${ok ? 'ok' : 'FAILED'} ${JSON.stringify(summary)}\n${join(out, 'verify.json')}`)
process.exit(ok ? 0 : 1)

/** Runs all checks once, in a process of its own that has the desktop for itself. */
function runAlone(browser) {
  console.error(`${browser}: waiting until no other test uses the desktop`)
  writeFileSync(partOf(browser), JSON.stringify({ failure: 'the run ended early' }))
  const command = [process.execPath, fileURLToPath(import.meta.url), '--only', browser, '--out', out]
  // One agent at a time may own the desktop. If the caller already does, waiting for the lock would never end.
  const [program, ...args] = existsSync('/usr/bin/flock') && !lockIsOurs() ? ['flock', '--close', LOCK, ...command] : command
  const { status, signal } = spawnSync(program, args, { stdio: ['ignore', 'inherit', 'inherit'], timeout: LIMIT + 30 * MINUTE })
  const part = JSON.parse(readFileSync(partOf(browser), 'utf8'))
  return status === 0 ? part : { ...part, failure: part.failure ?? `ended with ${signal ?? status}` }
}

async function runBrowser(browser) {
  let received
  const site = await serve(report => { received = report })
  const { open } = await import(browser === 'firefox' ? './verify/firefox.mjs' : './verify/chromium.mjs')
  // The text of a script: nothing on such a page listens to anything
  const driver = await open(browser, `${site.url}page.js`)
  console.error(`${browser} ${driver.version}`)
  const errors = []
  driver.page.on('pageerror', error => errors.push(String(error)))
  const limit = setTimeout(() => {
    console.error('the checks take too long')
    process.exit(1)
  }, LIMIT)
  try {
    const { checks, comparison } = await runChecks(driver, site.url, () => received)
    checks.push({ name: 'the-page-threw-no-error', status: errors.length === 0 ? 'passed' : 'failed', errors })
    return { version: driver.version, checks, comparison }
  } catch (error) {
    if (error instanceof Disturbed) return { version: driver.version, disturbed: error.message }
    throw error
  } finally {
    await driver.close()
    site.close()
    clearTimeout(limit)
  }
}

/** Whether this process inherited the lock, as it does under `flock target/browser.lock <command>`. */
function lockIsOurs() {
  if (!existsSync('/proc/self/fd')) return false
  return readdirSync('/proc/self/fd').some(descriptor => {
    try {
      return readlinkSync(`/proc/self/fd/${descriptor}`) === LOCK
    } catch {
      return false
    }
  })
}
