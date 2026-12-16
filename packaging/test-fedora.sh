#!/bin/sh
set -eu
rpm -V velora
desktop-file-validate /usr/share/applications/velora.desktop
export DISPLAY=:87 LIBGL_ALWAYS_SOFTWARE=1
Xvfb "$DISPLAY" -screen 0 1280x850x24 -nolisten tcp &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
sleep 1
velora /tmp &
app=$!
for i in $(seq 1 30); do
  sleep 1
  kill -0 "$app"
  if xwininfo -root -tree | grep '"Velora"'; then
    kill "$app"
    exit 0
  fi
done
exit 1
