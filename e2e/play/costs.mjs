// What a running game costs, read from Linux: processor time and time of the graphics card. Unlike the time between two frames this does not
// grow when other programs use the computer, so it can be compared while people work. Elsewhere there is nothing to read.
import { readdirSync, readFileSync } from 'node:fs'

const read = file => { try { return readFileSync(file, 'utf8') } catch { return '' } }
const list = folder => { try { return readdirSync(folder) } catch { return [] } }
const isNumber = name => /^\d+$/.test(name)
const sum = numbers => numbers.reduce((a, b) => a + b, 0)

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

/**
 * Milliseconds since the start: `game` is the thread of the rules and of everything that the game does itself, `drawing` the process of the
 * browser that hands the pictures over (in the desktop program all its other threads), `card` the graphics card. `null` if nothing can be read.
 */
export function costs(root = process.pid) {
  if (process.platform !== 'linux') return null
  const pids = family(root)
  const kind = pid => /--type=([\w-]+)/.exec(read(`/proc/${pid}/cmdline`))?.[1]
  const pages = pids.filter(pid => kind(pid) === 'renderer')
  const isBrowser = pages.length > 0
  const programs = isBrowser ? pages : pids.filter(pid => read(`/proc/${pid}/comm`).startsWith('thespade') && !read(`/proc/${pid}/cmdline`).includes('server'))
  const game = Math.max(0, ...programs.map(pid => ofThread(pid, pid)))
  const drawing = isBrowser ? sum(pids.filter(pid => kind(pid) === 'gpu-process').map(ofProgram)) : sum(programs.map(ofProgram)) - game
  return { game, drawing, card: ofCard(pids) }
}
