// Where a window opens: on a screen of its own that nobody sees (invisible.sh), so that it is in nobody's way and needs no lock.
import { spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { delimiter, join, resolve } from 'node:path'

export const SCRIPT = resolve(import.meta.dirname, 'invisible.sh')
/** What that script cannot do without: the first one draws the screen, the second one ends whatever is left on it. */
const NEEDS = ['kwin_wayland', 'systemd-run']

/** Is there such a screen on this computer, and are we not on it already? */
export function canHide({ platform = process.platform, env = process.env } = {}) {
  if (platform !== 'linux' || env.WAYLAND_DISPLAY?.startsWith('invisible-')) return false
  const folders = (env.PATH ?? '').split(delimiter)
  return NEEDS.every(program => folders.some(folder => existsSync(join(folder, program))))
}

/**
 * Runs this very script once more, with the same options, on a screen that nobody sees, and ends as it ends. Returns only if it cannot do so.
 * Nothing waits there for a screen to refresh: whoever measures time stays where he is.
 */
export function hide() {
  if (!canHide()) return
  const { status } = spawnSync(SCRIPT, [process.execPath, ...process.execArgv, ...process.argv.slice(1)], { stdio: 'inherit' })
  process.exit(status ?? 1)
}
