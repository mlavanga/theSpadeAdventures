// Boot of the browser game (plan section 6.4): looks at the browser, chooses the WebGL2 or the WebGPU bundle, starts it, and
// starts over on WebGL2 when the WebGPU bundle does not come up.
//
// The page provides (index.html):
//   #boot-config            JSON with the files of both bundles and the limits used here
//   #loading                shown until the game has drawn its first complete frame
//   #message-*              every text a player can read here; this script only shows, hides and fills in technical details
//   [data-action]           buttons: continue, close, reload
// A bundle provides:
//   default(files)          the initialiser written by wasm-bindgen; it returns after the game's main function
//   event thespade:ready    sent to window after the first complete frame
//   event thespade:failed   sent to window when the game cannot go on; `detail` says why
//   state(), command(json)  only in builds with test hooks; published as window.__thespade (plan section 6.8)

export const MESSAGES = {
  webgl: 'message-webgl', software: 'message-software', https: 'message-https', failure: 'message-failure',
}

const SOFTWARE = /swiftshader|llvmpipe|softpipe|swrast|software (rasterizer|renderer|adapter)|basic render/i
const LONGEST_REASON = 200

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
  const hints = probe.secure ? [] : ['https']
  const adapter = request.gpuFailure === null ? probe.webgpu.adapter : null
  // A software adapter is slower than WebGL2 on the real GPU, so only an explicit request may use it.
  if (adapter && (request.backend === 'gpu' || (request.backend === null && !adapter.software))) {
    return {
      bundle: 'gpu', reason: request.backend ? 'requested' : 'real-adapter',
      messages: adapter.software ? ['software', ...hints] : hints,
    }
  }
  if (!probe.webgl2) return { bundle: null, reason: 'no-webgl2', messages: ['webgl', ...hints] }
  return { bundle: 'gl', reason: whyNotGpu(probe, request), messages: probe.webgl2.software ? ['software', ...hints] : hints }
}

function whyNotGpu(probe, request) {
  if (request.gpuFailure !== null) return 'gpu-failed'
  if (request.backend === 'gl') return 'requested'
  if (!probe.secure) return 'insecure-origin'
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

/** The same page on the server's secure port. */
export function httpsAddress(href, port) {
  const url = new URL(href)
  url.protocol = 'https:'
  url.port = String(port)
  return url.href
}

/** WebGPU exists only in secure contexts, and having the API does not mean that there is an adapter behind it. */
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

async function probeBrowser(window, adapterLimitMs) {
  const { navigator } = window
  return {
    secure: window.isSecureContext,
    webgpu: await probeWebGpu(navigator.gpu, adapterLimitMs),
    webgl2: probeWebGl2(window.document),
    cores: navigator.hardwareConcurrency ?? null,
    memoryGb: navigator.deviceMemory ?? null,
    dpr: window.devicePixelRatio,
  }
}

/**
 * Calls `expired` once the page has been visible for `limitMs`. The browser draws no frames in a hidden tab, so a game that
 * was opened in the background is not late. Returns a function that calls the limit off.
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

async function boot(window) {
  const { document, location, performance } = window
  const element = id => document.getElementById(id)
  const config = JSON.parse(element('boot-config').textContent)
  const record = { request: readRequest(location.search), probe: null, choice: null, failure: null, timeline: {} }
  const mark = moment => { record.timeline[moment] = Math.round(performance.now()) }
  const hooks = { ready: false, state: () => ({ ready: hooks.ready, boot: record }), benchResult: null }
  window.__thespade = hooks

  const show = message => {
    const panel = element(MESSAGES[message])
    panel.hidden = false
    if (panel.getAttribute('role') === 'alertdialog') panel.querySelector('button')?.focus()
  }
  const continued = new Promise(resolve => {
    document.addEventListener('click', event => {
      const button = event.target.closest('[data-action]')
      if (!button) return
      if (button.dataset.action === 'reload') return location.reload()
      button.closest('[id^="message-"]').hidden = true
      if (button.dataset.action === 'continue') resolve()
    })
  })

  record.probe = await probeBrowser(window, config.adapterLimitMs)
  mark('probed')
  record.choice = chooseBundle(record.probe, record.request)
  const { bundle, messages } = record.choice
  for (const link of document.querySelectorAll('[data-https]')) {
    link.href = link.textContent = httpsAddress(location.href, config.httpsPort)
  }
  messages.forEach(show)
  const loading = element('loading')
  loading.hidden = !bundle || messages.includes('software')
  if (!bundle) return
  if (messages.includes('software')) await continued
  loading.hidden = false

  let callOffLimit = () => {}
  let suspect = ''
  const fail = reason => {
    if (hooks.ready || record.failure !== null) return
    callOffLimit()
    record.failure = reason
    if (bundle === 'gpu') return location.replace(fallbackAddress(location.href, reason))
    loading.hidden = true
    for (const detail of document.querySelectorAll('[data-failure]')) detail.textContent = reason
    show('failure')
  }
  window.addEventListener('thespade:failed', event => fail(String(event.detail)))
  window.addEventListener('thespade:ready', () => {
    if (record.failure !== null) return
    callOffLimit()
    hooks.ready = true
    mark('ready')
    loading.hidden = true
  }, { once: true })
  // A trap ends the program for good. Any other error may be harmless, so it only becomes the suspect if nothing is drawn.
  const notice = error => {
    if (error instanceof WebAssembly.RuntimeError) fail(String(error))
    else if (error) suspect = String(error)
  }
  window.addEventListener('error', event => notice(event.error))
  window.addEventListener('unhandledrejection', event => notice(event.reason))

  try {
    const files = config.bundles[bundle]
    const game = await import(new URL(files.module, document.baseURI).href)
    hooks.state = () => ({ ...readState(game), ready: hooks.ready, boot: record })
    if (game.command) hooks.command = json => game.command(typeof json === 'string' ? json : JSON.stringify(json))
    await game.default({ module_or_path: new URL(files.wasm, document.baseURI).href })
    mark('started')
  } catch (error) {
    return fail(String(error))
  }
  if (bundle !== 'gpu' || hooks.ready || record.failure !== null) return
  callOffLimit = limitVisibleTime({
    limitMs: config.gpuStartLimitMs,
    isVisible: () => document.visibilityState === 'visible',
    expired: () => fail(`not ready after ${config.gpuStartLimitMs / 1000} s. ${suspect}`.trim()),
  })
}

if (typeof document !== 'undefined') boot(window)
