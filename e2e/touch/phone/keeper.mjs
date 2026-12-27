// The game that somebody has saved on the phone before the script plays there. Meanwhile it waits in the folder "kept" of the app, and a copy of it lies
// on this computer: the first one goes with the app if that has to be removed. Nobody gets to see what is in it.
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { APP } from './adb.mjs'

export const DATABASE = 'thespade.db'
/** It, its backup copy, and the journals of SQLite: one that is left of a broken-off write belongs to its database and to no other. */
const NAME = /^thespade[\w.-]*\.db[\w-]*$/
/** A command gets no answer if somebody touches the cable, and the next one may. */
const TRIES = 3
const SCRIPT = fileURLToPath(new URL('../phone.mjs', import.meta.url))

const namesIn = folder => readdirSync(folder).filter(name => NAME.test(name)).sort()
const isSame = (one, other) => namesIn(one).join() === namesIn(other).join() &&
  namesIn(one).every(name => readFileSync(join(one, name)).equals(readFileSync(join(other, name))))

/** This folder, or with a number if there is one already: no copy ever takes the place of another one. */
function unused(folder) {
  for (let number = 1; ; number++) {
    const name = number === 1 ? folder : `${folder}-${number}`
    if (!existsSync(name)) return name
  }
}

/** The command that puts a copy on the phone. */
export const wayBack = folder => ['node', SCRIPT, '--give-back', folder].map(word => (/\s/.test(word) ? `"${word}"` : word)).join(' ')

export class Keeper {
  constructor(phone) {
    Object.assign(this, {
      phone,
      /** Whether the phone has said what there is. If it lets nobody into the folder of the app, only the game itself knows. */
      isSure: false,
      /** Whether something is put aside on the phone and has to go back, and the folder on this computer with the copy of it. */
      isKept: false, copy: null,
      /** Whether a broken-off run has put it aside. */
      isOlder: false,
      /** Folders with copies of games that lay on the phone as well, and do not go back. */
      others: [],
    })
  }

  /** The answer to a command inside the folder of the app, or '' if it does not end with one of the words. Only the app for tests lets one in. */
  async inside(command, words, before = '') {
    for (let tries = 0; tries < TRIES; tries++) {
      const answer = await this.phone.shell(`${before}run-as ${APP} sh -c '${command}'`)
      if (words.includes(answer.split(/\s/).at(-1))) return answer
    }
    return ''
  }

  /** The databases in a folder of the app, with their sizes. */
  async databasesIn(folder) {
    const answer = await this.inside(`wc -c ${folder}/*.db*; echo end`, ['end'])
    if (!answer) throw new Error('the phone does not answer')
    const lines = answer.split('\n').map(line => /^\s*(\d+) +\S*\/([^/\s]+)$/.exec(line)).filter(line => line && NAME.test(line[2]))
    return new Map(lines.map(([, size, name]) => [name, Number(size)]))
  }

  /**
   * Puts aside what is saved, if there is anything: on the phone, and as a copy in `folder` on this computer. What a broken-off run has put aside is
   * the older one and goes back; what lies in its place gets a copy too. After an error nothing may be played.
   */
  async keep(folder) {
    const answer = await this.inside(`if [ -f kept/${DATABASE} ]; then echo older; elif [ ! -f files/${DATABASE} ]; then echo none; ` +
      'elif rm -rf kept kept.new && mkdir kept.new && cp files/*.db* kept.new/ && mv kept.new kept; then echo kept; else rm -rf kept.new; echo refused; fi',
    ['older', 'none', 'kept', 'refused'])
    this.isSure = answer !== ''
    this.isOlder = answer === 'older'
    if (answer === 'refused') throw new Error('the phone cannot put it aside, perhaps for lack of room')
    if (this.isOlder && (await this.databasesIn('files')).has(DATABASE)) this.others.push(await this.copyOf('files', join(folder, 'other-game')))
    if (answer !== 'kept' && !this.isOlder) return
    // It goes back even if no copy of it gets here.
    this.isKept = true
    this.copy = await this.copyOf('kept', join(folder, 'saved-game'))
  }

  /** Copies the databases in a folder of the app to a new folder on this computer, and compares their sizes. */
  async copyOf(from, to) {
    const sizes = await this.databasesIn(from)
    const folder = unused(to)
    mkdirSync(folder, { recursive: true, mode: 0o700 })
    try {
      if (!sizes.has(DATABASE)) throw new Error(`${DATABASE} is missing`)
      for (const [name, size] of sizes) await this.fetch(`${from}/${name}`, join(folder, name), size)
    } catch (error) {
      // Nobody may take a part of a copy for the whole.
      rmSync(folder, { recursive: true, force: true })
      throw error
    }
    return folder
  }

  async fetch(from, file, size) {
    for (let tries = 1; ; tries++) {
      const { out } = await this.phone.adb(['exec-out', `run-as ${APP} cat ${from}`], { isBinary: true })
      writeFileSync(file, out, { mode: 0o600 })
      const { size: got } = statSync(file)
      if (got === size) return
      if (tries === TRIES) throw new Error(`${got} of ${size} bytes of ${from} arrived`)
    }
  }

  /** Puts a copy that lies on this computer where `giveBack` takes it from. What is there has been copied by `keep` before. */
  async bring(folder) {
    let isThere = await this.inside('rm -rf kept.new && mkdir kept.new && echo ready', ['ready'])
    if (isThere) {
      for (const name of namesIn(folder)) {
        await this.phone.adb(['shell', `run-as ${APP} sh -c 'cat > kept.new/${name}'`], { input: readFileSync(join(folder, name)) })
      }
      const sizes = await this.databasesIn('kept.new').catch(() => new Map())
      isThere = namesIn(folder).every(name => sizes.get(name) === statSync(join(folder, name)).size) &&
        await this.inside('[ ! -d kept.new ] || { rm -rf kept && mv kept.new kept; } && echo there', ['there'])
    }
    if (!isThere) throw new Error(`the copy in ${folder} did not reach the phone as a whole, so the saved game there stays the one that it was`)
    if (this.copy && !isSame(this.copy, folder)) this.others.push(this.copy)
    Object.assign(this, { isKept: true, copy: folder })
  }

  /**
   * Puts it back in its place and takes away whatever else the script has left there. First of all a journal: SQLite would bring what stands in it to
   * an end in the wrong database. True only if the phone has said that everything is done.
   */
  async giveBack() {
    const command = `[ -f kept/${DATABASE} ] && mkdir -p files && rm -f files/*.db-journal && cp kept/* files/ && ` +
      'for one in files/*.db*; do [ -f "kept/${one#files/}" ] || rm "$one"; done && rm -rf kept kept.new && echo back'
    // In one breath with the end of the game: as long as that one runs it may save once more.
    return Boolean(await this.inside(command, ['back'], `am force-stop ${APP} && `))
  }
}
