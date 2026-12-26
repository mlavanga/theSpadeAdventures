// What the commands of Android answer, as numbers and words. Pure functions, tested in phone.test.mjs with real answers.

const number = text => (text === undefined ? null : Number(text))
const first = (text, pattern) => pattern.exec(text)?.[1]

/** `adb devices -l`: who is there and in which state. A device that this computer may not open says "no permissions (...)". */
export function devicesOf(text) {
  const lines = text.split('\n').filter(line => /^\S+\s+\S/.test(line) && !line.startsWith('List of') && !line.startsWith('*'))
  return lines.map(line => {
    const [, serial, rest] = /^(\S+)\s+(.*)$/.exec(line)
    const state = rest.startsWith('no permissions') ? 'no permissions' : rest.split(/\s/)[0]
    return { serial, state, model: first(rest, /model:(\S+)/) ?? null }
  })
}

/** `dumpsys battery`. */
export function batteryOf(text) {
  const temperature = number(first(text, /^\s*temperature: (-?\d+)/m))
  return {
    level: number(first(text, /^\s*level: (\d+)/m)),
    celsius: temperature === null ? null : temperature / 10,
    isPlugged: /powered: true/.test(text),
  }
}

export const HEAT = ['none', 'light', 'moderate', 'severe', 'critical', 'emergency', 'shutdown']

/** `dumpsys thermalservice`: what the system thinks of it, the skin of the phone, and the hottest part. Values below 1 mean "not known". */
export function heatOf(text) {
  const now = text.split('Current temperatures from HAL')[1]?.split('Current cooling devices')[0] ?? text
  const parts = [...now.matchAll(/mValue=(-?[\d.]+), mType=(\d+), mName=([^,}]+), mStatus=(\d+)/g)]
    .map(([, value, type, name]) => ({ celsius: Number(value), type: Number(type), name: name.trim() }))
    .filter(({ celsius }) => celsius > 1 && celsius < 150)
  // Types of Android: 0 processor, 1 graphics chip, 2 battery, 3 skin.
  const most = parts => parts.sort((a, b) => b.celsius - a.celsius)[0] ?? null
  return {
    status: number(first(text, /Thermal Status: (\d+)/)),
    skin: most(parts.filter(({ type }) => type === 3))?.celsius ?? null,
    hottest: most(parts.filter(({ type }) => type <= 3)),
  }
}

/** `dumpsys meminfo <app>`, in MB. */
export function memoryOf(text) {
  const megabytes = pattern => {
    const kilobytes = first(text, pattern)
    return kilobytes === undefined ? null : Math.round(Number(kilobytes) / 1024)
  }
  return { total: megabytes(/TOTAL PSS:\s+(\d+)/), graphics: megabytes(/^\s*Graphics:\s+(\d+)/m), native: megabytes(/^\s*Native Heap:\s+(\d+)/m) }
}

/** `df /data`: MB that are free. */
export function roomOf(text) {
  const line = text.split('\n').find(line => /^\/|^tmpfs/.test(line))
  const free = line?.trim().split(/\s+/)[3]
  return free === undefined || !/^\d+$/.test(free) ? null : Math.round(Number(free) / 1024)
}

/** `wm size; wm density`: what holds now, which may differ from what the screen has. */
export function screenOf(text) {
  const size = /Override size: (\d+)x(\d+)/.exec(text) ?? /Physical size: (\d+)x(\d+)/.exec(text)
  const own = /Physical size: (\d+)x(\d+)/.exec(text)
  const density = first(text, /Override density: (\d+)/) ?? first(text, /Physical density: (\d+)/)
  return {
    size: size ? [Number(size[1]), Number(size[2])] : null,
    own: own ? [Number(own[1]), Number(own[2])] : null,
    density: number(density),
  }
}

/** `dumpsys display`: how often the screen shows a picture now, and how often it could. */
export function ratesOf(text) {
  const now = first(text, /mOverrideDisplayInfo=.*?renderFrameRate ([\d.]+)/) ?? first(text, /renderFrameRate ([\d.]+)/)
  const modes = first(text, /supportedModes \[(.*?)\]\s*,\s*(?:hdr|colorMode|appsSupported|supportedColorModes)/) ?? text
  const offered = [...modes.matchAll(/fps=([\d.]+)/g)].map(([, rate]) => Math.round(Number(rate)))
  return { now: now === undefined ? null : Math.round(Number(now)), offered: [...new Set(offered)].sort((a, b) => a - b) }
}

/** `getprop`: one line per property. */
export function propertiesOf(text) {
  return Object.fromEntries([...text.matchAll(/^\[([^\]]+)\]: \[(.*)\]$/gm)].map(([, name, value]) => [name, value]))
}

/** The graphics chip in `dumpsys SurfaceFlinger`. */
export const chipOf = text => first(text, /^GLES: (.+)$/m)?.replace(/, OpenGL ES.*$/, '').trim() ?? null

/**
 * `dumpsys SurfaceFlinger --timestats -dump`: what really reached the screen. `even` is the share of the pictures, in per cent, that stayed for
 * exactly one step of the wanted pace, `wish` the pace that the app has asked for. Null if the system keeps no such numbers.
 */
export function shownOf(text, app) {
  const layer = text.split(/\n(?=displayRefreshRate = )/).filter(part => new RegExp(`^layerName = .*${app}`, 'm').test(part))
    .sort((a, b) => count(b) - count(a))[0]
  if (!layer || !count(layer)) return null
  const bins = [...(/present2present histogram is as below:\n(.*)/.exec(layer)?.[1] ?? '').matchAll(/(\d+)ms=(\d+)/g)].map(([, time, number]) => [Number(time), Number(number)])
  const all = bins.reduce((sum, [, number]) => sum + number, 0)
  const between = (from, to) => bins.filter(([time]) => time >= from && time <= to).reduce((sum, [, number]) => sum + number, 0)
  return {
    rate: number(first(layer, /averageFPS = ([\d.]+)/)), dropped: number(first(layer, /droppedFrames = (\d+)/)),
    even: all ? Math.round((between(15, 18) / all) * 100) : null, screen: number(first(layer, /displayRefreshRate = (\d+)/)),
    wish: number(first(layer, /frameRate = ([\d.]+)/)),
  }
}

const count = part => number(first(part, /^totalFrames = (\d+)/m)) ?? 0

/**
 * `dumpsys window policy` and the line `mWakefulness=` of `dumpsys power`: whether somebody has to unlock the screen before anything can be
 * seen. Null if the phone did not answer.
 */
export function lockOf(text) {
  if (!/showing=|isKeyguardShowing=|mWakefulness=/.test(text)) return null
  const delegate = text.split('KeyguardServiceDelegate')[1] ?? text
  const showing = first(delegate, /\bshowing=(true|false)/) ?? first(text, /isKeyguardShowing=(true|false)/)
  const wakefulness = first(text, /mWakefulness=(\w+)/)
  return { isLocked: showing === 'true', isAwake: wakefulness ? wakefulness === 'Awake' : !/screenState=SCREEN_STATE_OFF/.test(delegate) }
}

/** `dumpsys window windows`: where the window of an app lies on the screen, [left, top, right, bottom], or null if it has none. */
export function frameOf(text, activity) {
  const window = text.split(/\n\s*Window #\d+ /).find(part => part.startsWith('Window{') && part.split('\n')[0].includes(activity))
  const frame = /\bframe=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]/.exec(window ?? '')
  return frame ? frame.slice(1).map(Number) : null
}

/** `dumpsys activity exit-info <app>`: why its processes have ended, the newest first. */
export function exitsOf(text) {
  return text.split(/ApplicationExitInfo #\d+:/).slice(1).map(part => ({
    pid: number(first(part, /\bpid=(\d+)/)),
    reason: first(part, /reason=\d+ \(([^)]*)\)/) ?? 'unknown',
    more: first(part, /subreason=\d+ \(([^)]*)\)/) ?? '',
    description: first(part, /description=(.*?) state=/) ?? '',
  }))
}

/**
 * Which row of the table in graphics.ron belongs to a reach: "row 6 of 15". Between two rows it is on its way.
 */
export function rowOf(reach, rows) {
  if (!rows.length || !(reach > 0)) return null
  const nearest = rows.reduce((best, row, i) => (Math.abs(row - reach) < Math.abs(rows[best] - reach) ? i : best), 0)
  return { row: nearest + 1, of: rows.length }
}

/** The reaches of `steps` in assets/data/graphics.ron. */
export const rowsOf = ron => [...(ron.split('steps: [')[1]?.split(']')[0] ?? '').matchAll(/\(reach: ([\d.]+)/g)].map(([, reach]) => Number(reach))

/** Colours for a terminal, in the lines of the engine. */
export const plain = line => line.replace(/\x1b\[[\d;]*m|\[\d+(?:;\d+)*m/g, '')

/** One line of `logcat -v threadtime`. */
export function lineOf(text) {
  const found = /^(\d\d-\d\d \d\d:\d\d:\d\d\.\d+)\s+(\d+)\s+(\d+)\s+([VDIWEFA])\s+(.*?)\s*: ?(.*)$/.exec(text)
  return found ? { time: found[1], pid: Number(found[2]), level: found[4], tag: found[5], text: plain(found[6]) } : null
}

/** Errors in the log that every app has and that say nothing about the game. */
const EXCUSED = [
  /Failed to open rendernode/, /TODO: /, /ClassLoader referenced unknown path/, /Unable to open libpenguin/, /no version information available/,
  // The test hooks move a pointer, and a phone has none.
  /could not set cursor position/, /requested operation is not supported by/,
  /Unable to match the desired swap behavior/, /failed to connect to camera/i, /ashmem/i, /Accessing hidden/,
]

/** What went wrong in the game, each thing once with how often it came, the worst first. Takes lines of `lineOf` that belong to it. */
export function complaintsOf(lines) {
  const seen = new Map()
  for (const { level, tag, text } of lines) {
    const isPanic = /panicked at|Fatal signal|FATAL EXCEPTION|has died|ANR in|lowmemorykiller|SIGSEGV|SIGABRT/.test(text)
    const isError = /\bERROR\b/.test(text) || level === 'E' || level === 'F'
    if (!(isPanic || isError) || EXCUSED.some(pattern => pattern.test(text))) continue
    // The engine writes every line twice: once by itself with a path in front, and once as the output of the program.
    const what = text.replace(/^\S+Z\s+/, '').replace(/^\/\S*?\.rs:?\d*\s*/, '').replace(/0x[0-9a-f]+/gi, '0x..').trim()
    const key = what.replace(/\d+/g, '#').slice(0, 120)
    const known = seen.get(key)
    if (known) known.count++
    else seen.set(key, { count: 1, isPanic, tag: tag.slice(0, 24), text: what })
  }
  return [...seen.values()].sort((a, b) => Number(b.isPanic) - Number(a.isPanic) || b.count - a.count)
}
