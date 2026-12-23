// Starts the program, publishes the test hooks (plan 6.8) and shows what the game received.
import start, { command, state } from './gl/spike-s3-input.js'

const element = id => document.getElementById(id)

export const hooks = {
  ready: false,
  state: () => JSON.parse(state()),
  command: request => command(typeof request === 'string' ? request : JSON.stringify(request)),
  // This page runs no benchmark; the delay from key to fixed step is part of state()
  benchResult: null,
}
window.__thespade = hooks

const ROWS = [
  ['Azione principale (Invio)', s => s.presses.main],
  ['Superpotere 1 (Tab)', s => s.presses.power1],
  ['Superpotere 2 (Maiusc)', s => s.presses.power2],
  ['Schivata (clic destro, Spazio)', s => s.presses.dodge],
  ['Tasti tenuti premuti', s => s.held.length],
  ['Ingrandimento (rotella, pizzico)', s => `${number(Math.exp(s.zoom), 2)}×`],
  ['Rotazione (trascina col destro o con Alt)', s => s.orbit.map(angle => `${number(angle * 180 / Math.PI, 0)}°`).join(' / ')],
  ['Clic', s => s.clicks],
  ['La pagina ha il fuoco', s => yes(s.focused)],
  ['Schermo intero (F)', s => yes(s.fullscreen)],
  ['Ritardo tasto → passo di gioco', s => s.delay.count ? `${number(s.delay.median, 1)} ms` : '–'],
]
const number = (value, digits) => value.toLocaleString('it-IT', { minimumFractionDigits: digits, maximumFractionDigits: digits })
const yes = value => value ? 'sì' : 'no'

function show(now, cells) {
  ROWS.forEach(([, read], index) => {
    const text = String(read(now))
    if (cells[index].textContent !== text) cells[index].textContent = text
  })
  element('paused').hidden = !now.paused
}

try {
  await start({ module_or_path: new URL('gl/spike-s3-input_bg.wasm', import.meta.url) })
  await new Promise(done => {
    const timer = setInterval(() => {
      if (hooks.state().frames < 3) return
      clearInterval(timer)
      done()
    }, 20)
  })
  const table = element('counts')
  const cells = ROWS.map(([title]) => {
    const row = table.insertRow()
    row.insertCell().textContent = title
    return row.insertCell()
  })
  const manual = new URLSearchParams(location.search).has('manual')
  const look = manual ? (await import('./checklist.js')).checklist(hooks.state) : () => {}
  setInterval(() => {
    const now = hooks.state()
    show(now, cells)
    look(now)
  }, 100)
  table.hidden = false
  element('message').hidden = true
  hooks.ready = true
} catch (error) {
  element('message').textContent = `La prova non è partita: ${error}`
  throw error
}
