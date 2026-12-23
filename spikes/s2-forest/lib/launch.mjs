// Builds the spike and starts it in Chrome or natively, one window at a time.
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, readlinkSync, rmSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = fileURLToPath(new URL('../../..', import.meta.url))
const SITE = join(ROOT, 'dist/spikes/s2-forest')
const BINARY = join(ROOT, 'target/release/spike-s2-forest')
const RUN_PAGE = join(ROOT, 'e2e/tools/run-page.mjs')
const LOCK = join(ROOT, 'target/browser.lock')

/** Runs a command to its end. `limit` is in seconds. */
async function finish(command, args, { limit, ...options } = {}) {
  const child = spawn(command, args, { cwd: ROOT, timeout: limit && limit * 1000, ...options })
  const output = { stdout: '', stderr: '' }
  for (const name of ['stdout', 'stderr']) child[name]?.setEncoding('utf8').on('data', text => { output[name] += text })
  const [code, signal] = await once(child, 'close')
  return { code, signal, ...output }
}

/** Builds the page and the release binary. Cargo skips what is up to date. */
export async function build() {
  const env = { ...process.env, PATH: `${join(homedir(), '.cargo/bin')}:${process.env.PATH}` }
  const cargo = async (...args) => {
    console.log(`cargo ${args.join(' ')}`)
    const { code, signal } = await finish('cargo', args, { env, stdio: 'inherit' })
    if (code !== 0) throw new Error(`cargo ${args[0]} failed with ${signal ?? code}`)
  }
  await cargo('xtask', 'build-web', '-p', 'spike-s2-forest', '--backend', 'gl', '--out', 'dist/spikes/s2-forest')
  cpSync(fileURLToPath(new URL('../web', import.meta.url)), SITE, { recursive: true })
  await cargo('build', '--release', '-p', 'spike-s2-forest', '-j', '4')
}

/** Whether this program was itself started under the lock (`flock target/browser.lock node ...`). */
const hasLock = readdirSync('/proc/self/fd').some(descriptor => {
  try {
    return readlinkSync(`/proc/self/fd/${descriptor}`) === LOCK
  } catch {
    return false
  }
})

/** Waits for the lock that keeps the windows of different agents apart. Call the result to give it back. */
export async function takeLock() {
  if (hasLock) return async () => {}
  const holder = spawn('flock', [LOCK, 'sh', '-c', 'echo held; cat'], { stdio: ['pipe', 'pipe', 'inherit'] })
  const closed = once(holder, 'close')
  const [first] = await Promise.race([once(holder.stdout, 'data'), closed])
  if (String(first).trim() !== 'held') throw new Error(`cannot lock ${LOCK}`)
  return async () => {
    holder.stdin.end()
    await closed
  }
}

/**
 * Opens the page full screen in Chrome and waits for the end of its run. Returns the state that the page reports, with the
 * browser and its renderer.
 */
export async function runInChrome(switches, { flags = [], shot, limit = 60 } = {}) {
  const args = [
    RUN_PAGE, '--serve', SITE, '--path', `/?${new URLSearchParams(switches)}`, '--fullscreen', '--timeout', String(limit * 1000),
    '--wait', 'window.__thespade?.benchResult', '--eval', 'window.__thespade.benchResult', ...flags.map(flag => `--flag=${flag}`),
    ...(shot ? ['--shot', shot] : []),
  ]
  const { code, signal, stdout, stderr } = await finish(process.execPath, args, { limit: limit + 20 })
  const report = stdout.trim() ? JSON.parse(stdout) : null
  if (code !== 0 || !report?.value) {
    const reason = [report?.failure, ...(report?.errors ?? []), stderr.trim()].filter(Boolean).join('; ')
    throw new Error(`Chrome: ${reason || `ended with ${signal ?? code}`}`.slice(0, 600))
  }
  return { ...report.value, browser: report.browser, renderer: report.page.renderer }
}

/** Runs the release binary full screen until the end of its run and returns the state that it reports. */
export async function runNative(switches, { shot, limit = 60 } = {}) {
  if (!existsSync(BINARY)) throw new Error(`${BINARY} is missing: run without --no-build`)
  const folder = mkdtempSync(join(tmpdir(), 's2-forest-'))
  try {
    const out = join(folder, 'result.json')
    const args = Object.entries({ ...switches, out, exit: 1, ...(shot ? { shot } : {}) }).map(pair => `--${pair.join('=')}`)
    const { code, signal, stdout, stderr } = await finish(BINARY, args, { limit })
    if (code !== 0) throw new Error(`the native run ended with ${signal ?? code}: ${`${stdout}${stderr}`.trim().slice(-500)}`)
    return JSON.parse(readFileSync(out, 'utf8'))
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}
