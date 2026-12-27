// The game on the phone: it listens at a socket and answers every line of JSON with one (crates/app/src/hooks.rs lists the commands).
import { createConnection } from 'node:net'
import { createInterface } from 'node:readline'
import { setTimeout as sleep } from 'node:timers/promises'

/** Longest time for one answer. */
const ANSWER_MS = 15_000

export class Game {
  /** Without a `port` adb makes a way to the `phone`, and it gets one. */
  constructor(phone, port = null) {
    Object.assign(this, { phone, port, socket: null, waiting: [], ends: 0 })
  }

  get isOpen() {
    return this.socket !== null
  }

  async open() {
    if (this.port === null) {
      const { out, error } = await this.phone.adb(['forward', 'tcp:0', 'localabstract:thespade'])
      this.port = Number(String(out).trim()) || null
      if (this.port === null) throw new Error(`adb opens no way to the game: ${error}`)
    }
    const socket = createConnection({ host: '127.0.0.1', port: this.port })
    socket.setNoDelay(true)
    await new Promise((done, fail) => { socket.once('connect', done); socket.once('error', fail) })
    const waiting = []
    const end = () => {
      if (this.socket === socket) { this.socket = null; this.ends++ }
      for (const { fail } of waiting.splice(0)) fail(new Error('the game has hung up'))
    }
    socket.on('error', () => {})
    socket.on('close', end)
    createInterface({ input: socket }).on('line', line => waiting.shift()?.done(JSON.parse(line)))
    Object.assign(this, { socket, waiting })
    // adb takes the call even if nobody listens on the phone.
    try { await this.ask({ state: true }) } catch (error) { socket.destroy(); throw error }
  }

  /** Waits until the game answers. Whoever can see that it has ended says so with `isAlive`, and nobody waits in vain. */
  async reach(seconds, isAlive = async () => true) {
    const end = Date.now() + seconds * 1000
    for (;;) {
      try { return await this.open() } catch (error) {
        if (!await isAlive()) throw new Error('the game has ended before it could answer')
        if (Date.now() > end) throw new Error(`the game does not answer within ${seconds} s (${error.message})`)
        await sleep(200)
      }
    }
  }

  ask(order) {
    if (!this.socket) return Promise.reject(new Error('the game has hung up'))
    return new Promise((done, fail) => {
      const timer = setTimeout(() => { fail(new Error(`the game gives no answer within ${ANSWER_MS / 1000} s`)); this.socket?.destroy() }, ANSWER_MS)
      const settle = how => value => { clearTimeout(timer); how(value) }
      this.waiting.push({ done: settle(done), fail: settle(fail) })
      this.socket.write(`${JSON.stringify(order)}\n`)
    })
  }

  send(...orders) {
    return Promise.all(orders.map(order => this.ask(order)))
  }

  async state() {
    return (await this.ask({ state: true })).state
  }

  /** Lets go of the game. The way through adb goes with `forget`. */
  close() {
    this.socket?.destroy()
    this.socket = null
  }

  async forget() {
    this.close()
    if (this.port !== null) await this.phone.adb(['forward', '--remove', `tcp:${this.port}`], { seconds: 5 })
    this.port = null
  }
}
