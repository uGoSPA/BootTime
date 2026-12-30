#!/bin/sh
# BootTime Windows CLI + MCP Installer (zero UAC) for Git Bash / MSYS2 / Cygwin.
#
# One-liner:
#   curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/cli.sh | sh
#
# Direct invocation:
#   sh scripts/cli.sh [--version <tag>]

set -eu

SCRIPT_DIR=""
case "${0:-}" in
    */*)
        dir_candidate="$(dirname "$0" 2>/dev/null || true)"
        if [ -n "$dir_candidate" ] && [ -f "${dir_candidate}/install.sh" ]; then
            SCRIPT_DIR="$dir_candidate"
        fi
        ;;
esac

if [ -n "$SCRIPT_DIR" ]; then
    exec sh "${SCRIPT_DIR}/install.sh" --cli "$@"
fi

curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.sh \
    | BOOTTIME_CLI_ONLY=1 sh -s -- "$@"
