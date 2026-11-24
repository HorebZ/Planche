#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 1 || ! -x "$1" ]]; then
  printf 'Usage: bash %s path/to/executable.AppImage\n' "$0" >&2
  exit 2
fi

test_dir=$(mktemp -d)
trap 'rm -rf -- "$test_dir"' EXIT
export XDG_DATA_HOME="$test_dir/data"
export XDG_CONFIG_HOME="$test_dir/config"
export XDG_CACHE_HOME="$test_dir/cache"

dbus-run-session -- xvfb-run -a bash -s -- "$1" "$test_dir/planche.log" <<'BASH'
env -u PLANCHE_TOKEN GDK_BACKEND=x11 APPIMAGE_EXTRACT_AND_RUN=1 "$1" >"$2" 2>&1 &
app_pid=$!
trap 'kill "$app_pid" 2>/dev/null || true' EXIT

if ! timeout 45s xdotool search --sync --onlyvisible --name '^Planche$' >/dev/null ||
   ! kill -0 "$app_pid" 2>/dev/null; then
  printf 'Planche did not open and keep a visible X11 window.\n' >&2
  cat "$2" >&2
  exit 1
fi

printf 'Planche opened a visible X11 window.\n'
BASH
