#!/bin/bash
# Runs a command while the virtual phone is there: e2e/touch/emulator.sh node e2e/touch/play.mjs --app dist/TheSpade-android-emulator.apk
#
# It waits until nobody else uses the virtual phone, starts it without a window, takes its lock screen and the messages of Android out of the way,
# runs the command and stops it again. The exit code is that of the command. Its number is emulator-5554. Never leave out `-s emulator-5554` when
# you call adb yourself: a real phone may be reachable over Wi-Fi, and `adb -e` has already found one.
#
# The virtual phone is made once (artifacts/full/android/NOTES.md): Android 15, x86_64, called "phone". It needs 5 GB of memory. The one with
# Android 16 has the same name in a folder of its own: ANDROID_AVD_HOME=$PWD/artifacts/full/android/avd-16 e2e/touch/emulator.sh ...
set -u
[ $# -gt 0 ] || { sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
root=$(dirname "$(realpath "$0")")/../..
android=$(realpath "$root/artifacts/full/android") || { echo "$root/artifacts/full/android is missing" >&2; exit 2; }
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
# 8>&-, here and below: the lock ends with this script and not with something that it leaves behind. The first call of adb may start its server,
# which lives on.
phone() { "$sdk/platform-tools/adb" -s emulator-5554 "$@" 8>&-; }

exec 8> "$android/emulator.lock"
flock -n 8 || { echo "somebody else uses the virtual phone; waiting"; flock 8; }
# One that has just been stopped is still known to adb for a moment.
for _ in $(seq 15); do phone get-state > /dev/null 2>&1 || break; sleep 1; done
if phone get-state > /dev/null 2>&1; then echo "a virtual phone runs already, though nobody has locked it" >&2; exit 2; fi

export ANDROID_AVD_HOME=${ANDROID_AVD_HOME:-$android/avd}
log=${EMULATOR_LOG:-$android/emulator.log}
setsid "$sdk/emulator/emulator" -avd phone -no-window -no-audio -no-boot-anim -gpu host -cores 3 -memory 2560 > "$log" 2>&1 < /dev/null 8>&- &
emulator=$!
stop() {
  phone emu kill > /dev/null 2>&1
  for _ in $(seq 20); do kill -0 "$emulator" 2> /dev/null || return; sleep 0.5; done
  kill "$emulator" 2> /dev/null
}
trap stop EXIT
trap 'exit 130' INT TERM HUP

for _ in $(seq 150); do
  [ "$(phone shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" = 1 ] && break
  kill -0 "$emulator" 2> /dev/null || { echo "the virtual phone does not start:" >&2; tail -5 "$log" >&2; exit 1; }
  sleep 2
done
[ "$(phone shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" = 1 ] || { echo "the virtual phone does not get ready within 5 minutes" >&2; exit 1; }
phone shell 'settings put system accelerometer_rotation 0; settings put system user_rotation 1; svc power stayon true; wm dismiss-keyguard
  settings put global window_animation_scale 0; settings put secure immersive_mode_confirmations confirmed; settings put global hide_error_dialogs 1' > /dev/null
# Without a code its lock screen goes by itself, but on a busy computer only after minutes. Until then no app gets a finger.
is_open() { phone shell dumpsys window policy 2> /dev/null | grep -A 1 KeyguardServiceDelegate | grep -q showing=false; }
for _ in $(seq 60); do
  is_open && break
  phone shell 'input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard' > /dev/null 2>&1
  sleep 3
done
is_open || echo "the virtual phone keeps its lock screen" >&2
sleep 5
"$@" 8>&-
