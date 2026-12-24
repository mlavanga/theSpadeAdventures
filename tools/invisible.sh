#!/bin/bash
# Runs a command on a screen of its own that nobody sees: tools/invisible.sh node e2e/play.mjs ...
#
# For pictures and for playing the game through while the real screen is in use: no lock, no window on the desktop of whoever sits here,
# several at a time. Browsers and the desktop program draw with the real graphics chip, 1920 x 1080. NOT for timing: the chip is shared
# with everything else, and nothing waits for a screen to refresh.
#
# It is a second KWin without an output, with its own message bus and its own settings. The exit code is that of the command.
set -u
[ $# -gt 0 ] || { sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
command -v kwin_wayland > /dev/null || { echo "tools/invisible.sh needs kwin_wayland (KDE Plasma)" >&2; exit 2; }
folder=$(mktemp -d "${TMPDIR:-/tmp}/invisible-XXXXXX")
trap 'rm -rf "$folder"' EXIT
screen=invisible-$$
{
  echo '#!/bin/bash'
  echo "export WAYLAND_DISPLAY=$screen XDG_SESSION_TYPE=wayland"
  # The programs keep the settings of the user, only KWin has its own.
  for name in XDG_CONFIG_HOME XDG_CACHE_HOME XDG_STATE_HOME; do
    if [ -n "${!name:-}" ]; then printf 'export %s=%q\n' "$name" "${!name}"; else echo "unset $name"; fi
  done
  printf '%q ' "$@"
  printf '> >(tee -a %q) 2>&1\n' "$folder/output"
  printf 'echo $? > %q\n' "$folder/code"
  printf 'kill "$(cat %q)" 2> /dev/null\n' "$folder/pid"
} > "$folder/run.sh"
chmod +x "$folder/run.sh"
: > "$folder/output"
tail -f -n +1 --pid=$$ "$folder/output" &
tail=$!
env -u DISPLAY -u WAYLAND_DISPLAY XDG_CONFIG_HOME="$folder/config" XDG_CACHE_HOME="$folder/cache" XDG_STATE_HOME="$folder/state" \
  dbus-run-session -- bash -c "echo \$\$ > '$folder/pid'; exec kwin_wayland --virtual --width 1920 --height 1080 --socket $screen --xwayland \
    --no-lockscreen --no-global-shortcuts --exit-with-session '$folder/run.sh'" > "$folder/kwin.log" 2>&1
sleep 0.3
kill $tail 2> /dev/null
code=$(cat "$folder/code" 2> /dev/null)
[ -n "$code" ] || { echo "The invisible screen ended before the command:" >&2; tail -5 "$folder/kwin.log" >&2; code=1; }
exit "$code"
