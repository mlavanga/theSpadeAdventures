#!/bin/sh
# Starts the server in the window of a terminal. "Gioca nel browser.desktop" opens the window and calls this, because a program that
# is started with a double click has no window on Linux: nobody would see the address, and nobody could end the server.
#
# If the server of this folder runs already, only the browser opens. That can go as soon as the server itself finds the one that runs.
cd "$(dirname "$0")" || exit 1

# The address of the server that runs from this folder. Linux lists the sockets of every process, and for every socket the port and
# whether somebody listens there (state 0A).
running() {
    for process in /proc/[0-9]*; do
        [ "$process/exe" -ef thespade-server ] || continue
        for socket in $(ls -l "$process/fd" | sed -n 's/.*socket:\[\([0-9]*\)\]$/\1/p'); do
            port=$(awk -v socket="$socket" '$4 == "0A" && $10 == socket { sub(".*:", "", $2); print $2 }' /proc/net/tcp /proc/net/tcp6)
            [ -n "$port" ] && echo "http://localhost:$((0x$port))" && return
        done
    done
} 2> /dev/null

# Of two quick double clicks only one gets this lock, and it keeps it as long as its server runs. The other one waits until that server
# listens. (1: somebody else has the lock. Any other failure means that there are no locks here.)
exec 9< thespade-server.sh
until address=$(running); [ -n "$address" ] || { flock -n 9; [ $? != 1 ]; }; do sleep 1; done

if [ -n "$address" ]; then
    echo "Il server è già acceso: $address"
    # In a session of its own, so that the browser stays open when this window closes.
    setsid xdg-open "$address" && exit
else
    # The server does not get the lock: it would hand it on to the browser.
    ./thespade-server --open 9<&- && exit
fi
echo "Premi Invio per chiudere."
read -r _
