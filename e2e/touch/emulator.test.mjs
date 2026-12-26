// The script around the virtual phone, with an adb and an emulator that are none: nothing outside of a temporary folder takes part, and nobody
// who uses the real one is disturbed.
//   node --test e2e/touch/emulator.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'

/** Like the real one: whoever calls first starts a server, which outlives everybody and keeps the files that it was given. */
const ADB = `#!/bin/bash
here=$(dirname "$0")
echo "$*" >> "$here/asked"
[ -e "$here/server" ] || { setsid sleep 60 > /dev/null 2>&1 < /dev/null & echo $! > "$here/server"; }
case "$*" in
  "-s emulator-5554 get-state") [ -e "$here/phone" ] ;;
  "-s emulator-5554 shell getprop sys.boot_completed") [ -e "$here/phone" ] && echo 1 ;;
  "-s emulator-5554 emu kill") kill "$(cat "$here/phone")"; rm "$here/phone" ;;
  # It puts its lock screen away only when it is asked for the second time.
  "-s emulator-5554 shell dumpsys window policy") printf "KeyguardServiceDelegate\n  showing=%s\n" "$([ -e "$here/open" ] && echo false || echo true)" ;;
  *KEYCODE_WAKEUP*) [ -e "$here/asked-once" ] && touch "$here/open"; touch "$here/asked-once" ;;
  "-s emulator-5554 shell "*) ;;
  *) echo "not the virtual phone: $*" >&2; exit 1 ;;
esac
`
const EMULATOR = `#!/bin/bash
echo $$ > "$(dirname "$0")/../platform-tools/phone"
exec sleep 60
`

const isAlive = pid => { try { return process.kill(pid, 0) } catch { return false } }

const title = 'a command gets a virtual phone without a lock screen, for itself alone; the lock ends with the script, also if adb has started its server there'
test(title, { skip: process.platform !== 'linux' }, () => {
  const folder = mkdtempSync(join(tmpdir(), 'emulator-'))
  const at = (...parts) => join(folder, ...parts)
  const put = (file, text) => { mkdirSync(dirname(file), { recursive: true }); writeFileSync(file, text); chmodSync(file, 0o755) }
  const numberIn = file => Number(readFileSync(file, 'utf8'))
  let server = null
  try {
    put(at('sdk/platform-tools/adb'), ADB)
    put(at('sdk/emulator/emulator'), EMULATOR)
    mkdirSync(at('artifacts/full/android'), { recursive: true })
    mkdirSync(at('e2e/touch'), { recursive: true })
    // Beside the copy it finds a folder for the lock of its own.
    copyFileSync(new URL('emulator.sh', import.meta.url), at('e2e/touch/emulator.sh'))
    const run = (...command) => spawnSync('bash', [at('e2e/touch/emulator.sh'), ...command], {
      encoding: 'utf8', timeout: 40_000, env: { ...process.env, ANDROID_HOME: at('sdk'), ANDROID_AVD_HOME: at('avd'), EMULATOR_LOG: at('log') },
    })
    const lock = at('artifacts/full/android/emulator.lock')
    const { status, stderr } = run('bash', '-c', `cp "${at('sdk/platform-tools/phone')}" "${at('seen')}"; [ -e "${at('sdk/platform-tools/open')}" ] || exit 2; flock -n "${lock}" true && exit 1; exit 7`)
    server = numberIn(at('sdk/platform-tools/server'))
    assert.equal(status, 7, `the exit code of the command: 2 if it finds the lock screen, 1 if somebody else could use the phone. ${stderr}`)
    assert.ok(isAlive(server), 'the server of adb lives on')
    assert.equal(spawnSync('flock', ['-n', lock, 'true']).status, 0, 'somebody still holds the lock after the script has ended')
    assert.ok(!isAlive(numberIn(at('seen'))) && !existsSync(at('sdk/platform-tools/phone')), 'the virtual phone still runs')
  } finally {
    if (server) process.kill(server)
    rmSync(folder, { recursive: true, force: true })
  }
})
