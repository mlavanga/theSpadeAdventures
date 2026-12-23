// Whether somebody is using this computer. The checks need the focus of the desktop: they must not take it from a person
// at work, and what a person types or clicks in the middle spoils the results.
import { readFileSync } from 'node:fs'

/** Milliseconds for which nobody may have touched anything before the checks begin */
const QUIET = 10_000

/**
 * Changes whenever the built-in keyboard, the trackpad or the touch screen reports something, because Linux counts their
 * interrupts. Events that a test sends to a browser do not count. A mouse on USB goes unnoticed, and where there are no
 * such counters, the desktop always seems quiet.
 */
export function touches() {
  try {
    // The keyboard controller, and devices on the I2C bus such as DELL09CC:00
    const lines = readFileSync('/proc/interrupts', 'utf8').split('\n')
    return lines.filter(line => /i8042|\b[A-Z]{4}[0-9A-F]{4}:\d\d/.test(line)).join('\n')
  } catch {
    return ''
  }
}

let latest = { touches: null, at: 0 }

/** Waits until nobody has touched the computer for a while, at the latest until `end`. Calls `busy` if somebody has. */
export async function quietDesktop(end, busy) {
  for (let announced = false; ;) {
    const now = touches()
    if (now !== latest.touches) {
      if (latest.touches !== null && !announced) {
        busy()
        announced = true
      }
      latest = { touches: now, at: Date.now() }
    }
    if (now === '' || Date.now() - latest.at >= QUIET || Date.now() > end) return
    await new Promise(done => setTimeout(done, 500))
  }
}
