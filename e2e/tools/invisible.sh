#!/bin/bash
# Runs a command on a screen of its own that nobody sees: e2e/tools/invisible.sh node e2e/play.mjs ...
#
# For pictures and for playing the game through while the real screen is in use: no lock, no window on the desktop of whoever sits here,
# several at a time. Browsers and the desktop program draw with the real graphics chip, 1920 x 1080. NOT for timing: the chip is shared
# with everything else, and nothing waits for a screen to refresh.
#
# It is a second KWin without an output, with its own message bus and its own settings. The command reads and writes where this script does,
# and the exit code is that of the command. Nothing that was started on this screen outlives the command, or the script if somebody kills it.
# Saved games of the desktop program go to a folder that is deleted at the end, unless THESPADE_STORAGE_FOLDER names another one.
set -u
[ $# -gt 0 ] || { sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
for program in kwin_wayland systemd-run; do
  command -v $program > /dev/null || { echo "$0 needs $program: it works on Linux with KDE Plasma and systemd" >&2; exit 2; }
done
folder=$(mktemp -d "${TMPDIR:-/tmp}/invisible-XXXXXX") || exit 2
screen=invisible-$$

# Many a program ends neither with its parent nor with its bus, so everything runs in a scope of systemd. This pipe closes when the script
# ends, whatever ends it. Then the scope is stopped, after two seconds by force, and nobody comes back before its last process has gone.
exec 9> >(trap '' HUP INT TERM; read -r; systemctl --user stop "$screen.scope" 2> /dev/null; rm -rf "$folder")
cleaner=$!

# A bus with no services to start. KWin asks the usual one for the portal of the desktop, and that brings along half a dozen programs, among
# them the store for passwords, which nobody needs here.
cat > "$folder/bus.conf" << 'END'
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
END
{
  echo '#!/bin/bash'
  echo "export WAYLAND_DISPLAY=$screen XDG_SESSION_TYPE=wayland"
  # The programs keep the settings of the user, only KWin has its own.
  for name in XDG_CONFIG_HOME XDG_CACHE_HOME XDG_STATE_HOME; do
    if [ -n "${!name:-}" ]; then printf 'export %s=%q\n' "$name" "${!name}"; else echo "unset $name"; fi
  done
  # The desktop program would go on with the saved game of whoever sits here. Whoever brings a home or a folder of their own keeps it.
  if [ -z "${THESPADE_STORAGE_FOLDER:-}" ] && [ "$HOME" = "$(getent passwd "$(id -u)" | cut -d: -f6)" ]; then
    printf 'export XDG_DATA_HOME=%q\n' "$folder/data"
  fi
  printf '%q ' "$@"
  echo '<&6 >&7 2>&8 6<&- 7>&- 8>&-'
  printf 'echo $? > %q\n' "$folder/code"
} > "$folder/run.sh"
chmod +x "$folder/run.sh"

env -u DISPLAY -u WAYLAND_DISPLAY XDG_CONFIG_HOME="$folder/config" XDG_CACHE_HOME="$folder/cache" XDG_STATE_HOME="$folder/state" \
  systemd-run --user --scope --quiet --collect --unit="$screen" --property=TimeoutStopSec=2 \
  dbus-run-session --config-file="$folder/bus.conf" -- \
  kwin_wayland --virtual --width 1920 --height 1080 --socket "$screen" --xwayland --no-lockscreen --no-global-shortcuts \
    --exit-with-session "$folder/run.sh" 6<&0 7>&1 8>&2 9>&- > "$folder/kwin.log" 2>&1
code=$(cat "$folder/code" 2> /dev/null)
[ -n "$code" ] || { echo "The invisible screen ended before the command:" >&2; tail -5 "$folder/kwin.log" >&2; code=1; }
exec 9>&-
wait "$cleaner"
exit "$code"
