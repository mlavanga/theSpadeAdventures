// The eyes of e2e/tools/witness.mjs inside the page. It runs before anything of the game, tells everything that the page says or complains about, and
// looks at the canvas in the moment in which the game hands a finished picture over. So it knows what the game has drawn, whatever the screen shows.
(() => {
  const say = (kind, data) => fetch(`/witness/${kind}`, { method: 'POST', body: JSON.stringify({ at: Math.round(performance.now()), ...data }) }).catch(() => {})
  const note = (level, text) => say('said', { level, text: String(text).slice(0, 3000) })
  for (const level of ['debug', 'log', 'info', 'warn', 'error']) {
    const original = console[level]
    console[level] = (...words) => { original.apply(console, words); note(level, words.join(' ')) }
  }
  // A program that has run out of memory ends without a word. Only the list of its functions tells where.
  addEventListener('error', event => note('pageerror', `${event.message} ${event.filename}:${event.lineno}\n${event.error?.stack ?? ''}`))
  addEventListener('unhandledrejection', event => note('pageerror', event.reason))
  for (const name of ['thespade:ready', 'thespade:failed']) addEventListener(name, event => note('event', `${name} ${event.detail ?? ''}`))
  /** The keys that have reached the page, wherever they were pressed. */
  const keys = []
  addEventListener('keydown', event => { if (!event.repeat) keys.push(event.isTrusted ? event.code : `${event.code} by itself`) }, true)
  document.addEventListener('visibilitychange', () => note('event', document.visibilityState))

  /** What the address wants to have changed in the canvas, to find out what helps: ?canvas={"alpha":false} */
  const changes = JSON.parse(new URLSearchParams(location.search).get('canvas') ?? '{}')
  let canvas = null
  let gl = null
  let presents = 0
  /** Batches of drawing commands that the engine still keeps, because the graphics card has not finished them. */
  let unfinished = 0
  /** The memory of the program. */
  let memory = null
  for (const name of ['instantiate', 'instantiateStreaming']) {
    const original = WebAssembly[name]
    WebAssembly[name] = async (...words) => {
      const made = await original.apply(WebAssembly, words)
      memory = (made.instance ?? made).exports.memory ?? memory
      return made
    }
  }
  const pulse = () => ({ presents, unfinished, memoryMb: memory && Math.round(memory.buffer.byteLength / 2 ** 20) })
  setInterval(() => { if (canvas) note('pulse', JSON.stringify(pulse())) }, 2000)
  /** What waits for the next finished picture. */
  let waiting = null
  let trace = null

  const { getContext } = HTMLCanvasElement.prototype
  HTMLCanvasElement.prototype.getContext = function (kind, options) {
    const isGame = this.id === 'game' && !gl
    const context = getContext.call(this, kind, isGame ? { ...options, ...changes } : options)
    if (isGame && context) {
      canvas = this
      gl = context
      watch()
    }
    return context
  }

  /** What may help a canvas that cannot be seen, without loading the page again. */
  const helps = {
    lifted: () => { canvas.style.transform = 'translateZ(0)' },
    alone: () => { for (const one of [...document.body.children]) if (!one.contains(canvas)) one.remove() },
    copied: () => {
      const copy = document.body.appendChild(Object.assign(document.createElement('canvas'), { width: canvas.width, height: canvas.height }))
      copy.style = 'position: fixed; inset: 0; width: 100%; height: 100%; pointer-events: none'
      const pen = copy.getContext('2d')
      always = () => pen.drawImage(canvas, 0, 0, copy.width, copy.height)
    },
  }
  let always = () => {}

  /** The game draws into textures of its own. Only the finished picture goes to the canvas, in one call. */
  function watch() {
    for (const name of ['drawArrays', 'blitFramebuffer']) {
      const original = gl[name]
      gl[name] = (...words) => {
        original.apply(gl, words)
        if (gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING) !== null) return
        presents++
        const wish = waiting
        waiting = null
        if (trace) endTrace()
        always()
        wish?.()
      }
    }
    const { fenceSync, deleteSync } = gl
    gl.fenceSync = (...words) => { unfinished++; return fenceSync.apply(gl, words) }
    gl.deleteSync = one => { unfinished--; deleteSync.call(gl, one) }
  }

  /** A game that has ended finishes no picture any more. */
  const LONGEST = 40_000
  const finished = use => new Promise((done, fail) => {
    const timer = setTimeout(() => { waiting = null; fail(new Error(`no picture for ${LONGEST / 1000} s: ${JSON.stringify(pulse())}`)) }, LONGEST)
    waiting = () => { clearTimeout(timer); done(use()) }
  })

  /** Pixels of what is bound for reading, the lowest row first. */
  function read(x, y, width, height, isFloat = false) {
    const pack = gl.getParameter(gl.PIXEL_PACK_BUFFER_BINDING)
    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null)
    const pixels = new (isFloat ? Float32Array : Uint8Array)(width * height * 4)
    gl.readPixels(x, y, width, height, gl.RGBA, isFloat ? gl.FLOAT : gl.UNSIGNED_BYTE, pixels)
    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, pack)
    return pixels
  }

  /** Colours of a few places of it: middle, bottom left, top right, from 0 to 1 with alpha. */
  const colours = (isFloat, [, , width, height]) => [[0.5, 0.5], [0.2, 0.2], [0.8, 0.8]]
    .map(([x, y]) => [...read(Math.floor(x * width), Math.floor(y * height), 1, 1, isFloat)].map(part => Number((isFloat ? part : part / 255).toFixed(3))))

  /** Everything on the canvas, as text. `toDataURL` would be shorter, but Safari on the Macs of GitHub has nothing to say there, although the pixels are there. */
  function whole() {
    const before = gl.getParameter(gl.READ_FRAMEBUFFER_BINDING)
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null)
    const pixels = read(0, 0, canvas.width, canvas.height)
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, before)
    let text = ''
    for (let at = 0; at < pixels.length; at += 0x8000) text += String.fromCharCode(...pixels.subarray(at, at + 0x8000))
    return btoa(text)
  }

  /** Looks at a framebuffer without leaving a trace. */
  function look(framebuffer, viewport) {
    const before = gl.getParameter(gl.READ_FRAMEBUFFER_BINDING)
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, framebuffer)
    try {
      if (!framebuffer) return { colours: colours(false, viewport), error: gl.getError() }
      const status = gl.checkFramebufferStatus(gl.READ_FRAMEBUFFER)
      const ask = what => gl.getFramebufferAttachmentParameter(gl.READ_FRAMEBUFFER, gl.COLOR_ATTACHMENT0, what)
      if (status !== gl.FRAMEBUFFER_COMPLETE || !ask(gl.FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE)) return { status, error: gl.getError() }
      const isFloat = ask(gl.FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE) === gl.FLOAT
      return { isFloat, samples: gl.getParameter(gl.SAMPLES), colours: colours(isFloat, viewport), error: gl.getError() }
    } finally {
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, before)
    }
  }

  /** From one finished picture to the next: every call with its error, and what each target holds when the next one takes its place. */
  function beginTrace() {
    const { prototype } = WebGL2RenderingContext
    const names = Object.getOwnPropertyNames(prototype).filter(name => typeof Object.getOwnPropertyDescriptor(prototype, name).value === 'function')
    trace = { calls: {}, errors: [], targets: [], count: 0, own: new Map() }
    for (const name of names) {
      if (['constructor', 'getError'].includes(name)) continue
      trace.own.set(name, Object.hasOwn(gl, name) ? gl[name] : null)
      const original = gl[name]
      gl[name] = (...words) => {
        const now = trace
        if (now && name === 'bindFramebuffer' && words[0] !== gl.READ_FRAMEBUFFER) {
          const drawn = gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING)
          trace = null
          const viewport = [...gl.getParameter(gl.VIEWPORT)]
          if (drawn) now.targets.push({ call: now.count, viewport, ...look(drawn, viewport) })
          trace = now
        }
        const answer = original.apply(gl, words)
        if (now && trace) {
          now.count++
          now.calls[name] = (now.calls[name] ?? 0) + 1
          const error = gl.getError()
          if (error && now.errors.length < 200) now.errors.push(`${now.count} ${name}(${words.map(word => typeof word === 'object' && word ? word.constructor.name : word).join(', ').slice(0, 200)}): ${error}`)
        }
        return answer
      }
    }
  }

  function endTrace() {
    const { own, ...found } = trace
    trace = null
    for (const [name, original] of own) {
      if (original) gl[name] = original
      else delete gl[name]
    }
    say('traced', found)
  }

  const about = () => {
    const names = gl.getExtension('WEBGL_debug_renderer_info')
    const { x, y, width, height } = canvas.getBoundingClientRect()
    const { display, visibility, opacity } = getComputedStyle(canvas)
    return {
      ...pulse(), renderer: gl.getParameter(names ? names.UNMASKED_RENDERER_WEBGL : gl.RENDERER), attributes: gl.getContextAttributes(), isLost: gl.isContextLost(),
      canvas: [canvas.width, canvas.height], buffer: [gl.drawingBufferWidth, gl.drawingBufferHeight], place: [x, y, width, height], style: [display, visibility, opacity],
      window: [innerWidth, innerHeight, devicePixelRatio], above: document.elementsFromPoint(innerWidth / 2, innerHeight / 2).map(one => one.id || one.localName),
      extensions: gl.getSupportedExtensions(), agent: navigator.userAgent, state: window.__thespade?.state(),
    }
  }

  const orders = {
    go: address => { location.href = address },
    /** The last picture on the canvas, with the colours that it really has there. Never by `toDataURL`: in Safari on those Macs every picture that is read after it is black. */
    see: () => finished(() => ({ pixels: whole(), ...about(), ...look(null, [0, 0, canvas.width, canvas.height]) })),
    trace: () => finished(() => { beginTrace(); return { presents } }),
    state: () => ({ ...pulse(), hasCanvas: Boolean(canvas), keys, hasFocus: document.hasFocus(), active: document.activeElement?.id, ...window.__thespade?.state(), plain: window.plain?.() }),
    help: name => helps[name](),
    /** A key for a page that gets none from outside. */
    press: async ({ key, hold }) => {
      const tell = kind => canvas.dispatchEvent(new KeyboardEvent(kind, { code: key, key: key === 'KeyW' ? 'w' : key, bubbles: true, cancelable: true }))
      tell('keydown')
      await new Promise(done => setTimeout(done, hold * 1000))
      tell('keyup')
    },
    goOn: () => document.querySelector('section:not([hidden]) [data-action=continue]')?.click(),
  }
  const page = Math.random().toString(36).slice(2)
  ;(async () => {
    for (;;) {
      try {
        const { id, name, word } = await (await fetch(`/witness/next?page=${page}`)).json()
        let answer
        try { answer = { value: await orders[name](word) } } catch (error) { answer = { error: String(error) } }
        await say('done', { id, ...answer })
      } catch {
        await new Promise(done => setTimeout(done, 500))
      }
    }
  })()
})()
