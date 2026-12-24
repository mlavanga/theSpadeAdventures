#!/bin/bash
# Runs a command on a screen of its own that nobody sees. How, says the script that does it.
exec "$(dirname "$(realpath "$0")")/../e2e/tools/invisible.sh" "$@"
