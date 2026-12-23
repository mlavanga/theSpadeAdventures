// Frame recorder for any page that draws with WebGL2 inside requestAnimationFrame. Load it as a classic script before the
// code that draws. It knows nothing about this spike, so other pages can copy it.
//
//   frameRecorder.start()                 frame intervals and main-thread time
//   frameRecorder.start({ count: true })  also draw calls and triangles per render pass; the wrappers cost time, so use
//                                         a run of its own and ignore its timing
//   frameRecorder.start({ gpu: true })    also GPU time per render pass, if the browser offers timer queries
//   frameRecorder.stop()                  the result; the frame that is still open does not count
//
// Main-thread time is the time spent inside the requestAnimationFrame callbacks of a frame.
(() => {
  const CAPACITY = 200_000
  const GL = WebGL2RenderingContext
  const nextFrame = window.requestAnimationFrame.bind(window)
  let session = null

  window.requestAnimationFrame = callback => nextFrame(time => {
    const start = performance.now()
    session?.enter(time, start)
    callback(time)
    session?.leave(performance.now() - start)
  })

  // Triangles of one call of each draw function. The last two belong to WEBGL_draw_instanced_base_vertex_base_instance.
  const inTriangles = (mode, count, instances = 1) =>
    (mode === GL.TRIANGLES ? count / 3 : mode === GL.TRIANGLE_STRIP || mode === GL.TRIANGLE_FAN ? count - 2 : 0) * instances
  const DRAWS = {
    drawArrays: (mode, first, count) => inTriangles(mode, count),
    drawElements: (mode, count) => inTriangles(mode, count),
    drawRangeElements: (mode, start, end, count) => inTriangles(mode, count),
    drawArraysInstanced: (mode, first, count, instances) => inTriangles(mode, count, instances),
    drawElementsInstanced: (mode, count, type, offset, instances) => inTriangles(mode, count, instances),
    drawArraysInstancedBaseInstanceWEBGL: (mode, first, count, instances) => inTriangles(mode, count, instances),
    drawElementsInstancedBaseVertexBaseInstanceWEBGL: (mode, count, type, offset, instances) =>
      inTriangles(mode, count, instances),
  }

  const summary = values => {
    const sorted = Float64Array.from(values).sort()
    const at = share => sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))] ?? 0
    const sum = sorted.reduce((total, value) => total + value, 0)
    return { count: sorted.length, avg: sum / (sorted.length || 1), p50: at(0.5), p95: at(0.95), p99: at(0.99), max: at(1) }
  }

  const range = values => ({
    min: Math.min(...values), avg: values.reduce((total, value) => total + value, 0) / values.length, max: Math.max(...values),
  })

  // Replaces a method for the time of a session.
  const patched = []
  const patch = (owner, name, wrap) => {
    const original = owner[name]
    if (typeof original !== 'function') return
    owner[name] = wrap(original)
    patched.push(() => { owner[name] = original })
  }

  class Session {
    intervals = new Float64Array(CAPACITY)
    busy = new Float64Array(CAPACITY)
    frames = 0
    time = null
    start = 0
    spent = 0
    // Called at every frame boundary; the argument is false for the rest of the frame in which the session started.
    onFrameEnd = []

    // Several callbacks can share a frame; they get the same time stamp.
    enter(time, start) {
      if (time === this.time) return
      const isWhole = this.time !== null && this.frames < CAPACITY
      if (isWhole) {
        this.intervals[this.frames] = start - this.start
        this.busy[this.frames] = this.spent
        this.frames++
      }
      this.onFrameEnd.forEach(end => end(isWhole))
      Object.assign(this, { time, start, spent: 0 })
    }

    leave(spent) {
      this.spent += spent
    }

    result() {
      const [interval, mainThread] = [this.intervals, this.busy].map(values => summary(values.subarray(0, this.frames)))
      return { frames: this.frames, interval_ms: interval, main_thread_ms: mainThread }
    }
  }

  // Follows which attachments are bound. That tells the render passes apart without knowing the engine: a shadow map has
  // depth only, the 3D view colour and depth, post-processing and interface colour only, and the last step draws to the page.
  const watchPasses = onPass => {
    const attached = { color: false, depth: false, isPage: true }
    let isNew = true
    const viewport = [0, 0]
    patch(GL.prototype, 'bindFramebuffer', original => function (target, framebuffer) {
      if (target !== GL.READ_FRAMEBUFFER) {
        Object.assign(attached, { color: false, depth: false, isPage: framebuffer == null })
        isNew = true
        onPass.begin?.(this)
      }
      return original.call(this, target, framebuffer)
    })
    const attach = (target, attachment, isSet) => {
      if (target === GL.READ_FRAMEBUFFER) return
      if (attachment === GL.COLOR_ATTACHMENT0) attached.color = isSet
      if (attachment === GL.DEPTH_ATTACHMENT || attachment === GL.DEPTH_STENCIL_ATTACHMENT) attached.depth = isSet
    }
    patch(GL.prototype, 'framebufferTexture2D', original => function (target, attachment, ...rest) {
      attach(target, attachment, rest[1] != null)
      return original.call(this, target, attachment, ...rest)
    })
    patch(GL.prototype, 'framebufferTextureLayer', original => function (target, attachment, ...rest) {
      attach(target, attachment, rest[0] != null)
      return original.call(this, target, attachment, ...rest)
    })
    patch(GL.prototype, 'framebufferRenderbuffer', original => function (target, attachment, ...rest) {
      attach(target, attachment, rest[1] != null)
      return original.call(this, target, attachment, ...rest)
    })
    patch(GL.prototype, 'viewport', original => function (x, y, width, height) {
      viewport[0] = width
      viewport[1] = height
      return original.call(this, x, y, width, height)
    })
    const kind = () => {
      if (attached.isPage) return 'present'
      if (!attached.color) return 'shadow'
      return attached.depth ? 'main' : 'post'
    }
    for (const [name, triangles] of Object.entries(DRAWS)) {
      patch(GL.prototype, name, original => function (...args) {
        if (isNew) onPass.name(`${kind()} ${viewport.join('x')}`)
        isNew = false
        onPass.draw?.(triangles(...args))
        return original.apply(this, args)
      })
    }
  }

  const countDraws = session => {
    const draws = []
    const triangles = []
    let [frameDraws, frameTriangles, passes, last] = [0, 0, [], []]
    watchPasses({
      name(name) {
        // A pass that the engine splits counts as one.
        if (passes.at(-1)?.pass !== name) passes.push({ pass: name, draws: 0, triangles: 0 })
      },
      draw(count) {
        frameDraws++
        frameTriangles += count
        passes.at(-1).draws++
        passes.at(-1).triangles += count
      },
    })
    session.onFrameEnd.push(isWhole => {
      if (isWhole && frameDraws > 0) {
        draws.push(frameDraws)
        triangles.push(frameTriangles)
        last = passes
      }
      ;[frameDraws, frameTriangles, passes] = [0, 0, []]
    })
    return () => ({ draws: range(draws), triangles: range(triangles), passes_of_last_frame: last })
  }

  const timePasses = session => {
    const totals = new Map()
    let [gl, extension, current, frames] = [null, null, null, 0]
    const waiting = []
    const close = () => {
      if (!current) return
      gl.endQuery(extension.TIME_ELAPSED_EXT)
      // A pass without a draw is a clear or a copy.
      waiting.push(current)
      current = null
    }
    const collect = () => {
      while (waiting.length && gl.getQueryParameter(waiting[0].query, gl.QUERY_RESULT_AVAILABLE)) {
        const { query, name } = waiting.shift()
        const milliseconds = gl.getQueryParameter(query, gl.QUERY_RESULT) / 1e6
        gl.deleteQuery(query)
        totals.set(name, (totals.get(name) ?? 0) + milliseconds)
      }
    }
    watchPasses({
      begin(context) {
        gl ??= context
        extension ??= gl.getExtension('EXT_disjoint_timer_query_webgl2')
        if (!extension) return
        close()
        current = { query: gl.createQuery(), name: 'other' }
        gl.beginQuery(extension.TIME_ELAPSED_EXT, current.query)
      },
      name(name) {
        if (current) current.name = name
      },
    })
    session.onFrameEnd.push(isWhole => {
      if (!extension) return
      close()
      collect()
      if (isWhole) frames++
    })
    return () => {
      if (!extension) return { gpu_ms: null }
      const passes = Object.fromEntries([...totals].map(([name, total]) => [name, total / frames]))
      return { gpu_ms: Object.values(passes).reduce((sum, value) => sum + value, 0), gpu_passes_ms: passes }
    }
  }

  window.frameRecorder = {
    start({ count = false, gpu = false } = {}) {
      this.stop()
      session = new Session()
      session.extras = [count && countDraws(session), gpu && timePasses(session)].filter(Boolean)
    },

    stop() {
      if (!session) return null
      const { extras } = session
      const result = Object.assign(session.result(), ...extras.map(extra => extra()))
      patched.splice(0).reverse().forEach(restore => restore())
      session = null
      return result
    },
  }
})()
