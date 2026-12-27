#!/bin/sh
# Starts the Forger server whenever you log in to this Mac. Needs no
# administrator. "install-service.sh remove" takes it away again, worlds and
# settings stay.
set -e
here=$(cd "$(dirname "$0")" && pwd)
place="$HOME/Library/Application Support/Forger Server"
agent="$HOME/Library/LaunchAgents/org.anyos.forger-server.plist"
launchctl bootout "gui/$(id -u)/org.anyos.forger-server" 2>/dev/null || true
if [ "$1" = remove ]; then
    rm -f "$agent" "$place/forger-server"
    exit
fi
mkdir -p "$place" "$HOME/Library/LaunchAgents"
cp "$here/forger-server" "$place/"
rm -f "$agent"
plutil -create xml1 "$agent"
plutil -insert Label -string org.anyos.forger-server "$agent"
plutil -insert ProgramArguments -array "$agent"
plutil -insert ProgramArguments.0 -string "$place/forger-server" "$agent"
plutil -insert RunAtLoad -bool true "$agent"
plutil -insert KeepAlive -dictionary "$agent"
plutil -insert KeepAlive.SuccessfulExit -bool false "$agent"
plutil -insert ExitTimeOut -integer 30 "$agent"
launchctl bootstrap "gui/$(id -u)" "$agent"
echo "Settings: $HOME/.forger/server.conf"
