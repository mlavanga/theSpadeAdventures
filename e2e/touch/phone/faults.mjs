// What can keep the phone from playing along, and what its owner has to do about it: one sentence each. Pure functions, tested in
// phone.test.mjs. The settings are those of a Samsung, with their English name and the Italian way to them.

const DEBUGGING = 'USB debugging (Impostazioni > Opzioni sviluppatore > Debug USB)'
const BLOCKER = 'Auto Blocker (Impostazioni > Sicurezza e privacy > Blocco automatico)'

/** Makers of phones by the number of their USB devices. Other phones are known by what they offer. */
const MAKERS = { '04e8': 'Samsung', '2717': 'Xiaomi', '18d1': 'Google', '22b8': 'Motorola', '2a70': 'OnePlus', '22d9': 'Oppo', '12d1': 'Huawei' }

/** Is it a phone? `interfaces` are class, subclass and protocol in hexadecimal: ff4201 is adb, 06.... are files and pictures. */
export function phoneOnCable(usb) {
  const phones = usb.filter(({ vendor, interfaces }) =>
    interfaces.includes('ff4201') || interfaces.some(kind => kind.startsWith('06')) || (vendor in MAKERS && !interfaces.some(kind => kind.startsWith('08'))))
  const phone = phones[0]
  return phone ? { name: phone.name || MAKERS[phone.vendor] || 'phone', takesCommands: phone.interfaces.includes('ff4201') } : null
}

/**
 * The device to work with, `{ serial }`, or what is wrong, `{ fault, say }`. `devices` is what adb lists, `usb` what hangs at the cable.
 */
export function chooseDevice({ devices, usb = [], wanted = null }) {
  const named = wanted ? devices.filter(({ serial, model }) => serial === wanted || model === wanted) : devices
  const ready = named.filter(({ state }) => state === 'device')
  if (ready.length === 1) return { serial: ready[0].serial }
  if (ready.length > 1) {
    // A real one goes before the emulator, and a cable before Wi-Fi.
    const real = ready.filter(({ serial }) => !serial.startsWith('emulator-'))
    const cable = real.filter(({ serial }) => !/[:.]/.test(serial))
    if (cable.length === 1) return { serial: cable[0].serial }
    if (real.length === 1) return { serial: real[0].serial }
    const names = ready.map(({ serial, model }) => (model ? `${serial} (${model})` : serial)).join(', ')
    return { fault: 'several', say: `Several devices answer: ${names}. Unplug all but one, or name it with --device <number>.` }
  }
  const has = state => named.some(device => device.state === state)
  if (has('unauthorized') || has('authorizing')) {
    return {
      fault: 'unauthorized',
      say: 'The phone asks "Allow USB debugging?" (Consentire debug USB?): unlock it, tick "Always allow from this computer" and tap Allow. ' +
        'No question to be seen? Unplug the cable and plug it in again.',
    }
  }
  if (has('no permissions')) {
    return { fault: 'no permissions', say: 'This laptop may not open the phone yet: unplug the cable, wait five seconds and plug it in again.' }
  }
  if (has('offline') || has('connecting')) {
    return { fault: 'offline', say: 'The phone is there but does not answer: unlock it, then unplug the cable and plug it in again.' }
  }
  if (named.length) return { fault: named[0].state, say: `The phone is in the state "${named[0].state}": start it as usual and unlock it.` }
  const phone = wanted ? null : phoneOnCable(usb)
  if (phone && !phone.takesCommands) {
    return {
      fault: 'no debugging',
      say: `The phone (${phone.name}) is plugged in but takes no commands: first switch ${BLOCKER} off, then ${DEBUGGING} on.`,
    }
  }
  if (phone) return { fault: 'unseen', say: `The phone (${phone.name}) is plugged in and ready, but adb does not see it: unplug the cable and plug it in again.` }
  if (wanted) return { fault: 'none', say: `The device ${wanted} is not there: plug it in, or leave out --device.` }
  return { fault: 'none', say: 'No phone is there: plug it in with a cable that carries data and not only power, and unlock it.' }
}

/** The screen is dark or locked, or the phone says nothing at all (null). */
export function lockFault(lock) {
  if (!lock) return { fault: 'silent', say: 'The phone does not answer any more: unlock it, unplug the cable and plug it in again.' }
  const { isAwake, isLocked } = lock
  if (!isAwake) return { fault: 'dark', say: 'The screen of the phone is off: press the button at its side and unlock it.' }
  if (isLocked) return { fault: 'locked', say: 'The phone is locked: unlock it with your finger or your code, and leave it lying there.' }
  return null
}

/** MB that installing takes: the app is copied first, and unpacked beside the old one. */
export const ROOM = 700
export const roomFault = free => (free !== null && free < ROOM
  ? { fault: 'no room', say: `Only ${free} MB are free on the phone, and the game needs ${ROOM}: delete a film or an app that you do not need.` }
  : null)

/** The names that xtask/src/android.rs asks for, and where the key lies in the main folder on the laptop of its owner. */
const WITH_KEY = 'THESPADE_KEY=artifacts/keys/thespade.jks THESPADE_KEY_PASSWORD_FILE=artifacts/keys/password.txt'

/**
 * The app for tests and the one for players replace each other on the phone, and Android does that only if both have the same key. They are what
 * `signerOf` says; if it says nothing about one of them, adb has to find out.
 */
export function keyFault(app, player, isEmulator = false) {
  if (!app || !player || app.sha256 === player.sha256) return null
  const [mine, other] = [app, player].map(({ sha256 }) => sha256.slice(0, 8))
  const isPlayerWrong = player.isForTrials && !app.isForTrials
  const command = `cargo xtask android${isPlayerWrong ? '' : isEmulator ? ' --emulator' : ' --test'}`
  return {
    fault: 'keys',
    say: `The app for tests (key ${mine}) and the app for players (key ${other}) are signed with different keys, so the phone would take only one of them. ` +
      `Nothing has been changed there. This builds the ${isPlayerWrong ? 'app for players' : 'app for tests'} with the key of the game, in the main folder:\n  ${WITH_KEY} ${command}`,
  }
}

/**
 * What `adb install` complained about. `isLate`: it never came back, because the phone waits for an answer. `isReturn`: the app for tests is there
 * and holds the saved game, so nobody may be told to remove it.
 */
export function installFault(text, isLate = false, isReturn = false) {
  const code = /INSTALL_[A-Z_]+/.exec(text)?.[0] ?? ''
  const says = say => ({ fault: code || 'install', say })
  if (code === 'INSTALL_FAILED_UPDATE_INCOMPATIBLE') {
    if (isReturn) return { ...says('it has another key than the app for tests. That one stays on the phone with the saved game in it: do not remove it.'), isFinal: true }
    return {
      ...says('The app on the phone has another key, so Android does not replace it. Nothing has been changed. Either remove it by hand (its saved game goes too), and this ' +
        'goes on by itself; or stop with Ctrl+C, and the app and its saved game stay as they are.'),
      needsRemoval: true,
    }
  }
  if (code === 'INSTALL_FAILED_VERSION_DOWNGRADE') {
    if (isReturn) return { ...says('it is older than the app for tests, and Android never goes back. That one stays on the phone with the saved game in it: do not remove it.'), isFinal: true }
    return { ...says('The phone has a newer version of the game than this app, and Android never goes back. Nothing has been changed. Name an app of that version with --app.'), isFinal: true }
  }
  if (code === 'INSTALL_FAILED_INSUFFICIENT_STORAGE' || /not enough space/i.test(text)) return says('There is no room on the phone: delete a film or an app that you do not need.')
  if (code === 'INSTALL_FAILED_USER_RESTRICTED') {
    return says('The phone refuses apps by cable: switch on "Install via USB" in the developer options (Installa tramite USB), and tap Install when it asks.')
  }
  if (code === 'INSTALL_FAILED_NO_MATCHING_ABIS') return { ...says('This app was made for another processor: name the right one with --app.'), isFinal: true }
  if (code === 'INSTALL_FAILED_OLDER_SDK') return { ...says('This device is too old: the game needs Android 9 or newer.'), isFinal: true }
  if (/VERIFICATION|ABORTED|REJECTED|BLOCKED|not allowed|restrict|denied/i.test(text)) {
    return says(`The phone refuses the app: switch ${BLOCKER} off, and if Play Protect asks, tap "More details" (Altri dettagli) and "Install anyway" (Installa comunque).`)
  }
  if (isLate) return says('The phone waits for an answer: look at its screen. If Play Protect asks, tap "More details" (Altri dettagli) and "Install anyway" (Installa comunque).')
  if (/device .*not found|no devices|device offline|unauthorized/i.test(text)) return says('The phone has gone: plug it in again and unlock it.')
  return says(`The phone did not take the app: ${text.trim().split('\n').pop()?.slice(0, 160) || 'it gave no reason'}.`)
}
