// Start of the game in the browser (plan 6.4): looks at the browser, chooses and downloads a bundle, starts it, and stays on watch.
//
// The page provides (index.html):
//   #boot-config            JSON with the files of the bundles and the limits used here
//   #loading                covers the canvas until the game has drawn its first complete picture, with #bar and a line per [data-stage]
//   #message-*              every text that a player can read. This script only shows, hides and fills in numbers and technical details
//   [data-action]           buttons: reload, continue, wait
// A bundle provides:
//   default(files)          the initialiser written by wasm-bindgen. It returns after the game's main function
//   event thespade:ready    sent to window after the first complete picture
//   event thespade:failed   sent to window when the game cannot go on. `detail` says why
//   state(), command(json)  only in builds with test hooks. Published as window.__thespade (plan 6.8)
//
// One more message: a section in the page and an entry in MESSAGES. One more bundle: an entry in #boot-config and a line in chooseBundle.

export const MESSAGES = {
  file: 'message-file', old: 'message-old', webgl: 'message-webgl', software: 'message-software', late: 'message-late',
  failure: 'message-failure', stopped: 'message-stopped',
}

const SOFTWARE = /swiftshader|llvmpipe|softpipe|swrast|software (rasterizer|renderer|adapter)|basic render/i
const LONGEST_REASON = 200
/** Bytes that no browser gives away in one piece. */
const TOO_MUCH = 24 * 2 ** 30
/** Milliseconds */
const CLEAR_UP_AGAIN = 300
/** So often, and with so many milliseconds in between, before a page that was loaded again downloads anything */
const ROOM = { times: 6, pause: 100 }

export const isSoftwareRenderer = name => SOFTWARE.test(name)

/** What the address asks for: a bundle, and whether this page was reloaded because the WebGPU bundle failed. */
export function readRequest(search) {
  const parameters = new URLSearchParams(search)
  const backend = parameters.get('backend')
  return { backend: ['gl', 'gpu'].includes(backend) ? backend : null, gpuFailure: parameters.get('gpu-failed') }
}

/**
 * Chooses the bundle. Pure, so that the whole table of cases is covered by tests.
 * @returns {{ bundle: 'gl' | 'gpu' | null, reason: string, messages: string[] }} keys of MESSAGES to show, most important first
 */
export function chooseBundle(probe, request) {
  if (!probe.webassembly) return { bundle: null, reason: 'no-simd', messages: ['old'] }
  const adapter = request.gpuFailure === null ? probe.webgpu?.adapter : null
  // A software adapter is slower than WebGL2 on the real graphics card, so only an explicit request may use it.
  if (adapter && (request.backend === 'gpu' || (request.backend === null && !adapter.software))) {
    return { bundle: 'gpu', reason: request.backend ? 'requested' : 'real-adapter', messages: adapter.software ? ['software'] : [] }
  }
  if (!probe.webgl2) return { bundle: null, reason: 'no-webgl2', messages: ['webgl'] }
  return { bundle: 'gl', reason: whyNotGpu(probe, request), messages: probe.webgl2.software ? ['software'] : [] }
}

function whyNotGpu(probe, request) {
  if (request.gpuFailure !== null) return 'gpu-failed'
  if (request.backend === 'gl') return 'requested'
  if (!probe.webgpu) return 'only-bundle'
  if (!probe.webgpu.api) return 'no-webgpu'
  return probe.webgpu.adapter ? 'software-adapter' : 'no-adapter'
}

/** The address of the second attempt. It names `gl` and the reason, so it can neither loop nor hide what happened. */
export function fallbackAddress(href, reason) {
  const url = new URL(href)
  url.searchParams.set('backend', 'gl')
  url.searchParams.set('gpu-failed', reason.slice(0, LONGEST_REASON) || 'unknown')
  return url.href
}

/** One instruction on 128 bits. The game is full of them, and of everything that is new in a browser it needs them most (Safari 16.4). */
const SIMD = [0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11]

export function probeWebAssembly(webassembly) {
  return webassembly?.validate?.(new Uint8Array(SIMD)) === true
}

/** WebGPU exists only on safe addresses, and having the interface does not mean that there is an adapter behind it. */
export async function probeWebGpu(gpu, limitMs) {
  if (!gpu) return { api: false, adapter: null }
  let timer
  try {
    const late = new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error(`no answer within ${limitMs} ms`)), limitMs)
    })
    // The same options as the engine uses, otherwise the answer could be about another adapter.
    const adapter = await Promise.race([gpu.requestAdapter({ powerPreference: 'high-performance' }), late])
    return { api: true, adapter: adapter && describeAdapter(adapter) }
  } catch (error) {
    return { api: true, adapter: null, error: String(error) }
  } finally {
    clearTimeout(timer)
  }
}

function describeAdapter(adapter) {
  const { vendor = '', architecture = '', device = '', description = '' } = adapter.info ?? {}
  // The mark moved from the adapter to its info.
  const marked = adapter.info?.isFallbackAdapter ?? adapter.isFallbackAdapter ?? false
  const software = marked || isSoftwareRenderer([vendor, architecture, device, description].join(' '))
  return { vendor, architecture, device, description, software }
}

/** Opens WebGL2 once to learn whether it exists and who draws it, and gives the context back. */
export function probeWebGl2(document) {
  const open = options => document.createElement('canvas').getContext('webgl2', options)
  const fast = open({ failIfMajorPerformanceCaveat: true })
  const gl = fast ?? open()
  if (!gl) return null
  let renderer = String(gl.getParameter(gl.RENDERER) ?? '')
  // Chromium hides the name behind an extension that Firefox calls deprecated.
  const names = /^(webkit webgl|mozilla)?$/i.test(renderer) && gl.getExtension('WEBGL_debug_renderer_info')
  if (names) renderer = String(gl.getParameter(names.UNMASKED_RENDERER_WEBGL) ?? '')
  gl.getExtension('WEBGL_lose_context')?.loseContext()
  return { renderer, software: !fast || isSoftwareRenderer(renderer) }
}

async function probeBrowser(window, config) {
  const { navigator } = window
  return {
    secure: window.isSecureContext,
    webassembly: probeWebAssembly(window.WebAssembly),
    webgpu: config.bundles.gpu ? await probeWebGpu(navigator.gpu, config.adapterLimitMs) : null,
    webgl2: probeWebGl2(window.document),
    cores: navigator.hardwareConcurrency ?? null,
    memoryGb: navigator.deviceMemory ?? null,
    dpr: window.devicePixelRatio,
  }
}

/** Bytes that will arrive after unpacking, or null if nobody says so. Our server tells the length of a packed file in a header of its own. */
export function fullLength(headers) {
  const length = headers.get('x-full-length') ?? (headers.get('content-encoding') ? null : headers.get('content-length'))
  return Number(length) || null
}

/**
 * Fetches a file. `arrived` hears of every piece: the share from 0 to 1, or null if the length is unknown.
 * `finished` settles with the last piece. If nothing at all arrives for `limitMs`, both fail.
 */
export async function download(fetch, url, limitMs, arrived) {
  const stop = new AbortController()
  let timer
  const expect = () => {
    clearTimeout(timer)
    timer = setTimeout(() => stop.abort(new Error(`nothing arrives any more: ${url}`)), limitMs)
  }
  expect()
  const response = await fetch(url, { signal: stop.signal })
  if (!response.ok) {
    clearTimeout(timer)
    throw new Error(`${response.status} ${url}`)
  }
  const total = fullLength(response.headers)
  // Only the copy is counted. The browser gets its own answer back, because it keeps the compiled program for the next time.
  const reader = response.clone().body.getReader()
  const count = async () => {
    let bytes = 0
    for (;;) {
      const { done, value } = await reader.read()
      if (done) return clearTimeout(timer)
      expect()
      bytes += value.length
      arrived(total && Math.min(bytes / total, 1))
    }
  }
  return { response, finished: count() }
}

/**
 * Calls `expired` once the page has been visible for `limitMs`. The browser draws no pictures in a hidden tab, so a game that was opened
 * in the background is not late. Returns a function that calls the limit off.
 */
export function limitVisibleTime({ limitMs, isVisible, expired }) {
  const step = 250
  let left = limitMs
  const timer = setInterval(() => {
    if (!isVisible()) return
    left -= step
    if (left > 0) return
    clearInterval(timer)
    expired()
  }, step)
  return () => clearInterval(timer)
}

/** What the program says about itself. It cannot answer before it is loaded or after a trap, and then the reason is the answer. */
export function readState(game) {
  try {
    return game.state ? JSON.parse(game.state()) : {}
  } catch (error) {
    return { stateError: String(error) }
  }
}

/**
 * Browsers start sound only while they handle a key or a click, and Safari insists that `resume()` is called right there. Safari also
 * interrupts sound, for a call or when the lid is closed, and leaves it at that. So every sound output of the game is remembered here and
 * woken by the next key or click. One that has run and was suspended by the game itself stays suspended.
 */
export function wakeSound(window) {
  const Original = window.AudioContext
  if (!Original) return
  const asleep = new Set()
  window.AudioContext = class AudioContext extends Original {
    constructor(...options) {
      super(...options)
      asleep.add(this)
      this.addEventListener('statechange', () => {
        if (this.state === 'interrupted') asleep.add(this)
        else if (this.state === 'running' || this.state === 'closed') asleep.delete(this)
      })
    }
  }
  const wake = () => {
    for (const context of asleep) context.resume().catch(() => {})
  }
  for (const gesture of ['keydown', 'pointerdown', 'pointerup', 'touchend', 'click']) {
    window.addEventListener(gesture, wake, { capture: true, passive: true })
  }
}

/** Leaving full screen and turning away from the page that are less than this apart (ms) belong together. */
const TOGETHER = 1000

/**
 * The bars of a browser take a third of a phone's height. So a tap on a touch screen asks for the whole screen, laid on its side: that also
 * turns the picture for everybody whose phone may not do it by itself. An iPhone offers neither, and the game goes on without it.
 *
 * Whoever leaves full screen has a reason and is not asked again. But a phone also leaves it when the player looks at something else for a
 * moment. Then the next tap brings it back.
 */
export function fillScreen(window) {
  const { document, performance, screen } = window
  if (!document.fullscreenEnabled) return
  let isWanted = true
  let leftAt = -Infinity
  let turnedAt = -Infinity
  // Browsers allow it only while they handle the end of a touch. The beginning does not count.
  window.addEventListener('touchend', () => {
    if (!isWanted || document.fullscreenElement) return
    document.documentElement.requestFullscreen({ navigationUI: 'hide' })?.catch(() => {})
  }, { capture: true, passive: true })
  document.addEventListener('fullscreenchange', () => {
    if (document.fullscreenElement) {
      isWanted = true
      screen.orientation?.lock?.('landscape')?.catch(() => {})
    } else {
      leftAt = performance.now()
      isWanted = document.hidden || leftAt - turnedAt < TOGETHER
    }
  })
  document.addEventListener('visibilitychange', () => {
    turnedAt = performance.now()
    isWanted ||= turnedAt - leftAt < TOGETHER
  })
}

/**
 * A page that is loaded again shares its process with the game that ran there before, and a browser throws that one away when it finds the time.
 * Until then there are two games in the memory, and three after the next time. No page can ask for it to be done now. But Chrome, Edge and Brave
 * clear up before they refuse a block of memory, which takes them a tenth of a second. Other browsers refuse at once.
 */
export function clearUp(window) {
  try {
    // Should one ever get it: nobody writes into it, so it takes no real memory, and it is forgotten at once.
    new window.ArrayBuffer(TOO_MUCH)
  } catch {
    // As expected
  }
}

/**
 * Makes room for the game. When the page was loaded again, something in the browser may hold the old game for up to half a second more. Whoever
 * downloads and compiles the new one meanwhile has both in the memory: 1.7 GB instead of 1.
 */
export async function makeRoom(window) {
  clearUp(window)
  if (window.performance.getEntriesByType?.('navigation')[0]?.type !== 'reload') return
  for (let time = 0; time < ROOM.times; time++) {
    await new Promise(done => window.setTimeout(done, ROOM.pause))
    clearUp(window)
  }
}

async function boot(window) {
  const { document, location, performance } = window
  const element = id => document.getElementById(id)
  const config = JSON.parse(element('boot-config').textContent)
  const record = { request: readRequest(location.search), probe: null, choice: null, failure: null, timeline: {} }
  const mark = moment => { record.timeline[moment] = Math.round(performance.now()) }
  const hooks = { ready: false, state: () => ({ ready: hooks.ready, boot: record }), benchResult: null }
  window.__thespade = hooks

  const panel = message => element(MESSAGES[message])
  const isAsked = () => Object.keys(MESSAGES).some(message => !panel(message).hidden)
  const show = message => {
    panel(message).hidden = false
    panel(message).querySelector('button').focus()
  }
  // The game listens to the whole page and keeps the keys from the browser. While a message waits for an answer it hears nothing: these
  // listeners are older than those of the game.
  for (const name of ['keydown', 'keyup', 'pointerdown', 'pointerup', 'wheel']) {
    window.addEventListener(name, event => { if (isAsked()) event.stopImmediatePropagation() }, { capture: true, passive: true })
  }
  const continued = new Promise(resolve => {
    document.addEventListener('click', event => {
      const button = event.target.closest('[data-action]')
      if (!button) return
      if (button.dataset.action === 'reload') return location.reload()
      button.closest('section').hidden = true
      if (button.dataset.action === 'continue') resolve()
      if (button.dataset.action === 'wait') limitStart()
    })
  })
  const loading = element('loading')
  const enter = stage => {
    for (const line of document.querySelectorAll('[data-stage]')) line.hidden = line.dataset.stage !== stage
  }
  const showShare = share => {
    element('bar').classList.toggle('is-open', share === null)
    element('bar').firstElementChild.style.width = share === null ? '' : `${share * 100}%`
    for (const text of document.querySelectorAll('[data-share]')) text.textContent = share === null ? '' : `${Math.floor(share * 100)}%`
  }

  let bundle = null
  let callOffLimit = () => {}
  let suspect = ''
  const fail = reason => {
    if (record.failure !== null) return
    callOffLimit()
    record.failure = reason
    if (!hooks.ready && bundle === 'gpu') return location.replace(fallbackAddress(location.href, reason))
    loading.hidden = true
    panel('late').hidden = true
    for (const detail of document.querySelectorAll('[data-failure]')) detail.textContent = reason.slice(0, LONGEST_REASON)
    show(hooks.ready ? 'stopped' : 'failure')
  }
  const limitStart = () => {
    callOffLimit = limitVisibleTime({
      limitMs: config.startLimitMs,
      isVisible: () => document.visibilityState === 'visible',
      expired: () => {
        if (bundle === 'gpu') fail(`not ready after ${config.startLimitMs / 1000} s. ${suspect}`.trim())
        else show('late')
      },
    })
  }
  window.addEventListener('thespade:failed', event => fail(String(event.detail)))
  window.addEventListener('thespade:ready', () => {
    if (record.failure !== null) return
    callOffLimit()
    hooks.ready = true
    mark('ready')
    loading.hidden = true
    panel('late').hidden = true
    element('game').focus({ preventScroll: true })
  }, { once: true })
  // The engine cannot go on after the graphics card was taken away, for example by a new driver or a long sleep.
  element('game').addEventListener('webglcontextlost', () => fail('WebGL context lost'))
  // A trap ends the program for good. Any other error may be harmless, so it only becomes the suspect if nothing is drawn.
  const notice = error => {
    if (error instanceof WebAssembly.RuntimeError) fail(String(error))
    else if (error) suspect = String(error)
  }
  window.addEventListener('error', event => notice(event.error))
  window.addEventListener('unhandledrejection', event => notice(event.reason))
  wakeSound(window)
  fillScreen(window)
  const room = makeRoom(window)
  // Whoever comes back to this address in another way than by loading it again
  setTimeout(() => clearUp(window), CLEAR_UP_AGAIN)

  try {
    record.probe = await probeBrowser(window, config)
    mark('probed')
    await room
    record.choice = chooseBundle(record.probe, record.request)
    const { messages } = record.choice
    bundle = record.choice.bundle
    messages.forEach(show)
    loading.hidden = messages.length > 0
    if (!bundle) return
    if (messages.length > 0) await continued
    loading.hidden = false

    const address = file => new URL(file, document.baseURI).href
    const files = config.bundles[bundle]
    enter('download')
    const [game, { response, finished }] = await Promise.all([
      import(address(files.module)),
      download(window.fetch.bind(window), address(files.wasm), config.downloadLimitMs, showShare),
    ])
    finished.then(() => {
      mark('downloaded')
      if (record.timeline.started === undefined) clearUp(window)
      enter('start')
      showShare(null)
    }, error => {
      // A program that runs has arrived, even if it keeps the browser so busy that the count comes too late.
      if (record.timeline.started === undefined) fail(String(error))
    })
    hooks.state = () => ({ ...readState(game), ready: hooks.ready, boot: record })
    if (game.command) hooks.command = json => game.command(typeof json === 'string' ? json : JSON.stringify(json))
    try {
      await game.default({ module_or_path: response })
    } catch (error) {
      // Not every browser compiles while it downloads. This one gets the whole file, unless the program itself has given up.
      if (record.failure !== null || error instanceof WebAssembly.RuntimeError) throw error
      const whole = await window.fetch(address(files.wasm))
      await game.default({ module_or_path: await whole.arrayBuffer() })
    }
    mark('started')
  } catch (error) {
    return fail(String(error))
  }
  if (!hooks.ready && record.failure === null) limitStart()
}

if (typeof document !== 'undefined') boot(window)
