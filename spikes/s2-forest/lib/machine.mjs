// What the machine is and what it is doing while a benchmark runs.
import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync } from 'node:fs'
import { cpus, release, totalmem } from 'node:os'

const read = path => {
  try {
    return readFileSync(path, 'utf8').trim()
  } catch {
    return null
  }
}

const output = (command, ...args) => {
  try {
    return execFileSync(command, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()
  } catch {
    return null
  }
}

export const isOnAc = () => read('/sys/class/power_supply/AC/online') === '1'

export const machine = () => ({
  model: read('/sys/class/dmi/id/product_name'),
  cpu: cpus()[0].model,
  threads: cpus().length,
  memory_gb: Math.round(totalmem() / 2 ** 30),
  os: read('/etc/os-release')?.match(/PRETTY_NAME="(.*)"/)?.[1] ?? null,
  kernel: release(),
  desktop: [process.env.XDG_CURRENT_DESKTOP, process.env.XDG_SESSION_TYPE].filter(Boolean).join(' '),
  chrome: output('google-chrome', '--version'),
  mesa: output('rpm', '-q', '--qf', '%{VERSION}', 'mesa-dri-drivers'),
})

const card = readdirSync('/sys/class/drm').find(name => /^card\d+$/.test(name))
const zone = readdirSync('/sys/class/thermal').find(name => read(`/sys/class/thermal/${name}/type`) === 'x86_pkg_temp')

/** Processes that belong to showing a window, whoever opened it. */
const DESKTOP = new Set(['kwin_wayland', 'Xwayland', 'plasmashell'])

/** Clock ticks (100 per second) used so far by each process, with its parent and name. */
function processes() {
  const found = new Map()
  for (const id of readdirSync('/proc').filter(name => /^\d+$/.test(name))) {
    const stat = read(`/proc/${id}/stat`)
    if (!stat) continue
    const end = stat.lastIndexOf(')')
    const fields = stat.slice(end + 2).split(' ')
    found.set(Number(id), {
      name: stat.slice(stat.indexOf('(') + 1, end), parent: Number(fields[1]), ticks: Number(fields[11]) + Number(fields[12]),
    })
  }
  return found
}

const isOurs = (id, all) => {
  for (let at = id; at > 1; at = all.get(at)?.parent ?? 0) if (at === process.pid) return true
  return DESKTOP.has(all.get(id)?.name)
}

const cores = readdirSync('/sys/devices/system/cpu').filter(name => /^cpu\d+$/.test(name))
const clockOf = core => Number(read(`/sys/devices/system/cpu/${core}/cpufreq/scaling_cur_freq`)) / 1000

/** Samples other processes, temperature, GPU clock and the clock of the fastest core until `stop` is called for the first time. */
export function watch(interval = 1000) {
  const start = Date.now()
  const others = new Map()
  const [clocks, cpuClocks, temperatures] = [[], [], []]
  let before = processes()
  const sample = () => {
    const now = processes()
    for (const [id, { name, ticks }] of now) {
      const used = ticks - (before.get(id)?.ticks ?? 0)
      if (used > 0 && !isOurs(id, now)) others.set(name, (others.get(name) ?? 0) + used)
    }
    before = now
    cpuClocks.push(Math.max(...cores.map(clockOf)))
    if (card) clocks.push(Number(read(`/sys/class/drm/${card}/gt_act_freq_mhz`)))
    if (zone) temperatures.push(Number(read(`/sys/class/thermal/${zone}/temp`)) / 1000)
  }
  const timer = setInterval(sample, interval)
  let result = null
  return {
    stop() {
      if (result) return result
      clearInterval(timer)
      sample()
      const seconds = (Date.now() - start) / 1000
      const mean = values => (values.length ? Math.round(values.reduce((a, b) => a + b, 0) / values.length) : null)
      const busiest = [...others].sort((a, b) => b[1] - a[1])
      const busy = ticks => Number((ticks / 100 / seconds).toFixed(2))
      result = {
        other_cpu_cores: busy(busiest.reduce((sum, [, ticks]) => sum + ticks, 0)),
        other_processes: busiest.filter(([, ticks]) => busy(ticks) >= 0.1).slice(0, 5)
          .map(([name, ticks]) => `${name} ${busy(ticks)}`),
        gpu_mhz: mean(clocks), cpu_mhz: mean(cpuClocks), package_celsius: mean(temperatures), load_1m: Number(read('/proc/loadavg')?.split(' ')[0]),
      }
      return result
    },
  }
}

const pause = milliseconds => new Promise(done => setTimeout(done, milliseconds))

/** Waits until the rest of the machine is calm, but never longer than `limit` seconds. Returns the seconds waited. */
export async function waitForCalm(limit, cores = 0.6) {
  const start = Date.now()
  for (;;) {
    const watcher = watch(500)
    await pause(1500)
    const { other_cpu_cores } = watcher.stop()
    const waited = Math.round((Date.now() - start) / 1000)
    if (other_cpu_cores < cores || waited >= limit) return waited
    await pause(1500)
  }
}
