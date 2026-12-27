// What a running game costs, read from Linux: processor time, time of the graphics card, and memory. Unlike the time between two frames this does not
// grow when other programs use the computer, so it can be compared while people work, as long as the clock was about the same: a hot laptop
// lowers it, and the same work takes up to four times as long. Elsewhere there is nothing to read.
import { readdirSync, readFileSync } from 'node:fs'

const read = file => { try { return readFileSync(file, 'utf8') } catch { return '' } }
const list = folder => { try { return readdirSync(folder) } catch { return [] } }
const isNumber = name => /^\d+$/.test(name)
const sum = numbers => numbers.reduce((a, b) => a + b, 0)
const number = file => Number(read(file)) || 0

/** This program and everything that it has started. */
function family(root) {
  const parents = list('/proc').filter(isNumber).map(name => {
    const stat = read(`/proc/${name}/stat`)
    return [Number(name), Number(stat.slice(stat.lastIndexOf(')') + 2).split(' ')[1])]
  })
  const found = [root]
  for (const pid of found) found.push(...parents.filter(([, parent]) => parent === pid).map(([child]) => child))
  return found
}

/** What a process of Chrome and its relatives is there for: `renderer` for a page, `gpu-process`, ... */
const kind = pid => /--type=([\w-]+)/.exec(read(`/proc/${pid}/cmdline`))?.[1]

/** Milliseconds that a thread has used a processor. */
const ofThread = (pid, thread) => Number(read(`/proc/${pid}/task/${thread}/schedstat`).split(' ')[0] || 0) / 1e6
const ofProgram = pid => sum(list(`/proc/${pid}/task`).map(thread => ofThread(pid, thread)))

/** Milliseconds that the graphics card has worked for these programs. Several files may belong to one client. */
function ofCard(pids) {
  const clients = new Map()
  for (const pid of pids) {
    for (const file of list(`/proc/${pid}/fdinfo`)) {
      const text = read(`/proc/${pid}/fdinfo/${file}`)
      const busy = /^drm-engine-(?:render|gfx):\s+(\d+) ns/m.exec(text)
      if (busy) clients.set(/^drm-client-id:\s+(\d+)/m.exec(text)?.[1], Number(busy[1]) / 1e6)
    }
  }
  return sum([...clients.values()])
}

/** The columns of a table. */
export const COSTS = ['processor', 'game', 'drawing', 'card']

/**
 * How fast the processor and the graphics card (of Intel) run at this moment, in hundredths of the clock that Linux names as their highest one. `null` if nobody says.
 * Some computers leave the boost out of that: a processor in the cloud ran at 148 %.
 */
export function clocks() {
  const share = (now, highest) => (now > 0 && highest > 0 ? 100 * now / highest : null)
  const cores = list('/sys/devices/system/cpu').filter(name => /^cpu\d+$/.test(name)).map(name => `/sys/devices/system/cpu/${name}/cpufreq`)
  const card = list('/sys/class/drm').map(name => `/sys/class/drm/${name}`).find(folder => number(`${folder}/gt_max_freq_mhz`) > 0)
  return {
    processor: share(sum(cores.map(folder => number(`${folder}/scaling_cur_freq`))), sum(cores.map(folder => number(`${folder}/cpuinfo_max_freq`)))),
    card: share(number(`${card}/gt_act_freq_mhz`), number(`${card}/gt_max_freq_mhz`)),
  }
}

/**
 * Milliseconds since the start: `processor` is all work of the browser or of the desktop program, `card` the graphics card. Chrome and its
 * relatives have a process of its own for two parts of the first one: `game` is the thread of the rules and of everything that the game does
 * itself, `drawing` hands the pictures over. Elsewhere these are `null`: the desktop program does both on the same threads. `null` instead of
 * all this if there is nothing to read.
 */
export function costs(root = process.pid) {
  if (process.platform !== 'linux') return null
  const programs = family(root).filter(pid => pid !== root && read(`/proc/${pid}/comm`).trim() !== 'thespade-server')
  const pages = programs.filter(pid => kind(pid) === 'renderer')
  const isDivided = pages.length > 0
  return {
    processor: sum(programs.map(ofProgram)),
    game: isDivided ? Math.max(...pages.map(pid => ofThread(pid, pid))) : null,
    drawing: isDivided ? sum(programs.filter(pid => kind(pid) === 'gpu-process').map(ofProgram)) : null,
    card: ofCard(programs),
  }
}

/**
 * Megabytes in the process of a page, of the largest one if there are several: what it has for itself and its share of what others use as well,
 * also what Linux has moved to the disk. Without the graphics card. `null` if there is no such process or nothing to read.
 */
export function memory(root = process.pid) {
  if (process.platform !== 'linux') return null
  const sizes = family(root).filter(pid => kind(pid) === 'renderer').map(pid => {
    const text = read(`/proc/${pid}/smaps_rollup`)
    return sum(['Pss', 'SwapPss'].map(name => Number(new RegExp(`^${name}:\\s+(\\d+) kB`, 'm').exec(text)?.[1] ?? 0))) / 1024
  })
  return sizes.length ? Math.max(...sizes) : null
}
