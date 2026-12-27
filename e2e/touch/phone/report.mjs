// What the script has found, for somebody who holds the phone in his hand: at most two pages, the worst things first. Pure functions, tested in
// phone.test.mjs.
import { HEAT } from './reads.mjs'

/** A picture that stays longer than this was late: one and a half refreshes at 60 a second. */
export const LATE_MS = 25
const WIDTH = 118

/** Many times between pictures, in milliseconds, as numbers that say something. */
export function paceOf(times) {
  const sorted = times.toSorted((a, b) => a - b)
  const share = part => Number((sorted[Math.round((sorted.length - 1) * part)] ?? NaN).toFixed(1))
  const seconds = times.reduce((sum, time) => sum + time, 0) / 1000
  const late = times.filter(time => time > LATE_MS).length
  return {
    seconds: Number(seconds.toFixed(1)), pictures: times.length, rate: Number((times.length / seconds).toFixed(1)),
    p95: share(0.95), p99: share(0.99), longest: share(1), latePerMinute: Math.round((late / seconds) * 60),
  }
}

/** Where Automatica came to rest: the last setting, and for how many seconds it had held. `series` is `[{ at (s), pixels, row }]`. */
export function restOf(series) {
  if (!series.length) return null
  const same = (a, b) => a.pixels?.[1] === b.pixels?.[1] && a.row?.row === b.row?.row
  const last = series.at(-1)
  let first = series.length - 1
  while (first > 0 && same(series[first - 1], last)) first--
  const changes = series.filter((entry, i) => i > 0 && !same(entry, series[i - 1])).length
  return { ...last, held: Math.round(last.at - series[first].at), changes }
}

/**
 * What is wrong, the worst first: `[{ weight, text }]`. 100: the game does not work; 60: it can be felt; 30: worth a look.
 */
export function problemsOf(found) {
  const problems = []
  const add = (weight, text) => problems.push({ weight, text })
  for (const { step, reason } of found.failed ?? []) add(reason.startsWith('no time') ? 10 : 80, `${step}: ${reason}`)
  for (const end of found.ends ?? []) add(100, `the game ended by itself while ${end.step}: ${end.why}`)
  for (const { isPanic, text, count } of found.complaints ?? []) add(isPanic ? 95 : 35, `log: ${text.slice(0, 200)}${count > 1 ? ` (${count} times)` : ''}`)
  for (const pace of found.paces ?? []) {
    const what = `${pace.level}, ${pace.what}`
    // Alta may be too much for a phone: Automatica is there for that.
    const weight = pace.level === 'Automatica' ? 70 : pace.level === 'Alta' ? 25 : 50
    if (pace.rate < 55) add(weight + (60 - pace.rate) / 4, `${what}: only ${pace.rate} pictures a second (60 are wanted)`)
    else if (pace.p95 > 20) add(weight - 15, `${what}: uneven, every twentieth picture takes more than ${pace.p95} ms`)
    if (pace.longest > 150) add(weight - 10, `${what}: it stood still for ${Math.round(pace.longest)} ms once`)
  }
  for (const { what, seconds } of found.starts ?? []) if (seconds > 15) add(55, `${what} start: ${seconds.toFixed(0)} s until the title`)
  const hot = Math.max(...(found.heat ?? []).map(({ status }) => status ?? 0), 0)
  if (hot > 0) add(40 + hot * 10, `the phone calls its own heat "${HEAT[hot]}" (${hot} of 6)`)
  const last = found.heat?.at(-1)
  if (last?.celsius >= 42) add(60, `the battery is ${last.celsius} degrees warm`)
  const memory = Math.max(...(found.memory ?? []).map(({ total }) => total ?? 0), 0)
  if (memory > 2000) add(45, `the game takes ${memory} MB of memory`)
  return problems.sort((a, b) => b.weight - a.weight)
}

/** Breaks a long line between two words; the next ones begin with `indent`. */
const wrap = (text, indent = '    ') => {
  const begin = /^ */.exec(text)[0]
  const lines = []
  let line = ''
  for (const word of text.trim().split(/ +/)) {
    if (line && indent.length + line.length + word.length + 1 > WIDTH) { lines.push(line); line = word } else line += (line && ' ') + word
  }
  return [...lines, line].map((line, i) => (i ? indent : begin) + line).join('\n')
}

/** After a line break comes a command. That one stays in one piece, so that somebody can copy it. */
const withCommand = text => {
  const [words, ...commands] = text.split('\n')
  return [wrap(`  ${words}`), ...commands.map(command => `    ${command}`)].join('\n')
}

const pad = (value, width) => String(value ?? '-').padStart(width)
const size = pixels => (pixels ? `${pixels[0]}x${pixels[1]}` : '-')
const minutes = seconds => `${Math.floor(seconds / 60)}:${String(Math.round(seconds % 60)).padStart(2, '0')}`

export function reportOf(found) {
  const lines = []
  const say = (...more) => lines.push(...more)
  const { device = {}, app = {} } = found
  say(`TheSpade Adventures on ${device.name ?? 'an unknown device'}`, `${found.started}, ${minutes(found.seconds ?? 0)} minutes`)
  if (found.isShared) say(wrap('On an emulator that shares its computer with others: the speeds only show that the script works, they say nothing about a phone.'))
  say('')

  const problems = problemsOf(found)
  const isIdle = !found.steps?.some(({ result }) => result !== 'left out')
  say(problems.length ? 'WHAT IS WRONG, the worst first' : isIdle ? 'NOTHING WAS PLAYED: the part AFTERWARDS says what became of the phone' : 'NOTHING IS WRONG')
  const shown = problems.slice(0, 14)
  shown.forEach(({ text }, i) => say(wrap(`${String(i + 1).padStart(2)}. ${text}`, '    ')))
  if (problems.length > shown.length) say(`    and ${problems.length - shown.length} more in run.json`)
  say('')

  if (found.proven?.length) say('WHAT WORKS', ...found.proven.map(text => wrap(`  + ${text}`, '    ')), '')

  say('PICTURES PER SECOND (60 are wanted)')
  say(`  ${'level'.padEnd(11)}${'doing'.padEnd(10)}${pad('a second', 9)}${pad('95 % below', 12)}${pad('longest', 9)}${pad('late', 6)}${pad('even', 7)}${pad('image', 11)}${pad('step', 9)}${pad('work', 9)}  what`)
  for (const pace of found.paces ?? []) {
    const { shown } = pace
    say(`  ${pace.level.padEnd(11)}${pace.what.padEnd(10)}${pad(pace.rate, 9)}${pad(`${pace.p95} ms`, 12)}${pad(`${Math.round(pace.longest)} ms`, 9)}${pad(pace.latePerMinute, 6)}` +
      `${pad(shown?.even === null || !shown ? '-' : `${shown.even} %`, 7)}${pad(size(pace.pixels), 11)}${pad(pace.row ? `${pace.row.row} of ${pace.row.of}` : '-', 9)}` +
      `${pad(pace.busy === null || pace.busy === undefined ? '-' : `${pace.busy} ms`, 9)}  ${pace.note ?? ''}`)
  }
  say(wrap('  late: pictures in a minute that took longer than 25 ms. even: how many stayed on the screen for just one sixtieth of a second, as Android ' +
    'counts them. image: size of the 3D image. step: row of the table in graphics.ron. work: of the game for one picture, without the graphics chip.'))
  const rest = found.rest
  if (rest) {
    say(wrap(`  Automatica came to rest at ${size(rest.pixels)}, step ${rest.row?.row} of ${rest.row?.of}, and had held it for ${rest.held} s when it was looked at last` +
      ` (${rest.changes} changes since the start).`))
  }
  say('')

  say('START, MEMORY, HEAT')
  for (const { what, seconds } of found.starts ?? []) say(`  ${what} start: ${seconds.toFixed(1)} s until the title`)
  for (const { at, when, total, graphics } of found.memory ?? []) say(`  memory ${when} (${minutes(at)}): ${total ?? '-'} MB${graphics ? `, ${graphics} MB of them for graphics` : ''}`)
  for (const { at, when, celsius, skin, status, level, hottest } of found.heat ?? []) {
    say(`  heat ${when} (${minutes(at)}): battery ${celsius ?? '-'} degrees at ${level ?? '-'} %${skin ? `, skin ${skin}` : ''}${hottest ? `, ${hottest.name} ${hottest.celsius}` : ''}; Android says "${HEAT[status] ?? 'nothing'}"`)
  }
  say('')

  say('THE DEVICE')
  for (const [name, value] of Object.entries(device)) if (name !== 'name' && value) say(wrap(`  ${name}: ${value}`))
  for (const [name, value] of Object.entries(app)) if (value) say(wrap(`  ${name}: ${value}`))
  say('')

  if (found.pictures?.length) say('PICTURES in this folder', wrap(`  ${found.pictures.join(', ')}`), '')
  if (found.after?.length) say('AFTERWARDS', ...found.after.map(withCommand), '')
  say('All numbers: run.json. The log of the game: log.txt.')
  return `${lines.join('\n')}\n`
}
