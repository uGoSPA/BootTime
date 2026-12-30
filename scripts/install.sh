#!/bin/sh
# BootTime Windows Installer for Git Bash / MSYS2 / Cygwin.
#
# One-liner (Full desktop GUI + CLI + MCP, default):
#   curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.sh | sh
#
# CLI + MCP only (zero UAC):
#   curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/cli.sh | sh
#
# Pin version or select CLI-only mode via environment variables:
#   BOOTTIME_VERSION=v3.0.0 BOOTTIME_CLI_ONLY=1 \
#     curl -fsSL https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.sh | sh
#
# Direct invocation:
#   sh scripts/install.sh [--version <tag>] [--cli] [--full]

set -eu

REPO="uGoSPA/BootTime"
VERSION="${BOOTTIME_VERSION:-}"
CLI_ONLY="${BOOTTIME_CLI_ONLY:-0}"
EXPLICIT_FULL="${BOOTTIME_INSTALL_FULL:-0}"
TMPDIR_WORK=""

usage() {
    cat <<'EOF'
Usage: install.sh [--version <tag>] [--cli] [--full]

Installs BootTime on Windows from Git Bash, MSYS2, or Cygwin.
By default, downloads and launches the full NSIS desktop GUI setup installer.

Options:
  --version <tag>   Install a specific release tag (e.g. v3.0.0).
                    Can also be set via BOOTTIME_VERSION.
  --cli             Install CLI + MCP only (zero UAC) to %LOCALAPPDATA%\BootTime\bin.
                    Can also be set via BOOTTIME_CLI_ONLY=1.
  --full            Explicitly select the full NSIS desktop GUI setup installer (default).
                    Can also be set via BOOTTIME_INSTALL_FULL=1.
  -h, --help        Show this help message.
EOF
}

die() {
    printf 'Error: %s\n' "$1" >&2
    exit 1
}

is_truthy() {
    case "$(printf '%s' "${1:-}" | tr '[:upper:]' '[:lower:]')" in
        1|true|yes|on) return 0 ;;
        *) return 1 ;;
    esac
}

cleanup() {
    if [ -n "$TMPDIR_WORK" ] && [ -d "$TMPDIR_WORK" ]; then
        rm -rf "$TMPDIR_WORK"
    fi
}

trap cleanup EXIT INT TERM

while [ $# -gt 0 ]; do
    case "$1" in
        --version)
            [ $# -ge 2 ] || die "--version requires a tag argument."
            VERSION="$2"
            shift 2
            ;;
        --version=*)
            VERSION="${1#--version=}"
            shift
            ;;
        --cli)
            CLI_ONLY="1"
            shift
            ;;
        --full)
            EXPLICIT_FULL="1"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "Unknown option: $1 (try --help)"
            ;;
    esac
done

# Ensure we are running inside a Windows shell (Git Bash / MSYS2 / Cygwin).
UNAME_S="$(uname -s 2>/dev/null || echo unknown)"
case "$UNAME_S" in
    MINGW*|MSYS*|CYGWIN*) ;;
    *)
        if [ "${OS:-}" != "Windows_NT" ]; then
            die "BootTime targets Windows. Run this script in Git Bash, MSYS2, or Cygwin on Windows (detected: $UNAME_S)."
        fi
        ;;
esac

command -v curl >/dev/null 2>&1 || die "curl is required."
command -v sha256sum >/dev/null 2>&1 || die "sha256sum is required."

detect_arch() {
    raw_arch=""
    if command -v powershell.exe >/dev/null 2>&1; then
        raw_arch="$(powershell.exe -NoProfile -NonInteractive -Command '[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()' 2>/dev/null | tr -d '\r\n' || true)"
    fi
    if [ -z "$raw_arch" ]; then
        if [ -n "${PROCESSOR_ARCHITEW6432:-}" ]; then
            raw_arch="$PROCESSOR_ARCHITEW6432"
        elif [ -n "${PROCESSOR_ARCHITECTURE:-}" ]; then
            raw_arch="$PROCESSOR_ARCHITECTURE"
        else
            raw_arch="$(uname -m 2>/dev/null || echo unknown)"
        fi
    fi

    case "$(printf '%s' "$raw_arch" | tr '[:upper:]' '[:lower:]')" in
        arm64|aarch64) printf '%s' "arm64" ;;
        x64|amd64|x86_64) printf '%s' "x64" ;;
        *) die "Unsupported Windows architecture '$raw_arch'. Supported architectures: x64, arm64." ;;
    esac
}

extract_tag_name() {
    # Extract top-level "tag_name": "..." from GitHub release JSON without requiring jq.
    printf '%s' "$1" | tr -d '\r' | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1
}

fetch_release_tag() {
    if [ -n "$VERSION" ]; then
        for candidate in "$VERSION" "v$VERSION"; do
            json="$(curl -fsSL -H 'Accept: application/vnd.github+json' -H 'User-Agent: BootTime-Installer' \
                "https://api.github.com/repos/${REPO}/releases/tags/${candidate}" 2>/dev/null || true)"
            if [ -n "$json" ]; then
                tag="$(extract_tag_name "$json")"
                if [ -n "$tag" ]; then
                    printf '%s' "$tag"
                    return 0
                fi
            fi
            case "$candidate" in
                v*) break ;;
            esac
        done
        die "Could not find GitHub release for version '$VERSION' in $REPO."
    fi

    json="$(curl -fsSL -H 'Accept: application/vnd.github+json' -H 'User-Agent: BootTime-Installer' \
        "https://api.github.com/repos/${REPO}/releases/latest")" || die "Failed to fetch latest release metadata from GitHub."
    tag="$(extract_tag_name "$json")"
    [ -n "$tag" ] || die "Could not parse tag_name from GitHub release metadata."
    printf '%s' "$tag"
}

verify_sha256() {
    sums_file="$1"
    asset_name="$2"
    asset_file="$3"

    expected="$(awk -v target="$asset_name" '
        BEGIN { count = 0; conflict = 0; target_lc = tolower(target) }
        /^[[:space:]]*#/ || /^[[:space:]]*$/ { next }
        {
            sub(/\r$/, "")
            if (length($1) == 64 && $1 ~ /^[0-9a-fA-F]+$/) {
                hash = tolower($1)
                rest = $0
                sub(/^[[:space:]]*[^[:space:]]+[[:space:]]+\*?/, "", rest)
                sub(/^\.[\/\\]/, "", rest)
                sub(/[[:space:]]+$/, "", rest)
                if (tolower(rest) == target_lc) {
                    if (count > 0 && hash != prev) {
                        conflict = 1
                    }
                    prev = hash
                    count++
                }
            }
        }
        END {
            if (conflict) { exit 3 }
            if (count == 0) { exit 2 }
            print prev
        }
    ' "$sums_file")" || {
        rc=$?
        if [ "$rc" -eq 3 ]; then
            die "Fail-closed: SHA256SUMS.txt contains conflicting hashes for '$asset_name'."
        fi
        die "Fail-closed: SHA256SUMS.txt does not contain an entry for '$asset_name'."
    }

    actual="$(sha256sum "$asset_file" | awk '{print tolower($1)}')"
    [ -n "$actual" ] || die "Fail-closed: failed to compute SHA-256 for '$asset_name'."
    if [ "$actual" != "$expected" ]; then
        die "Fail-closed: SHA-256 mismatch for '$asset_name'. Expected: $expected, Actual: $actual"
    fi
    printf 'SHA-256 verified (%s).\n' "$actual"
}

to_posix_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -u "$1"
    else
        printf '%s' "$1"
    fi
}

to_win_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -w "$1"
    else
        printf '%s' "$1"
    fi
}

update_user_path() {
    win_dir="$1"
    command -v powershell.exe >/dev/null 2>&1 || {
        printf "Warning: powershell.exe not found; add '%s' to your Windows User PATH manually.\n" "$win_dir" >&2
        return 0
    }
    BOOTTIME_BIN_DIR="$win_dir" powershell.exe -NoProfile -NonInteractive -Command '
        $ErrorActionPreference = "Stop"
        $target = $env:BOOTTIME_BIN_DIR.Trim().TrimEnd("\")
        $current = [Environment]::GetEnvironmentVariable("Path", "User")
        if ($null -eq $current) { $current = "" }
        $entries = @($current -split ";" | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne "" })
        $found = $false
        foreach ($entry in $entries) {
            if ($entry.TrimEnd("\").Equals($target, [System.StringComparison]::OrdinalIgnoreCase)) {
                $found = $true
                break
            }
        }
        if (-not $found) {
            $entries += $target
            [Environment]::SetEnvironmentVariable("Path", ($entries -join ";"), "User")
            Write-Host "Added $target to User PATH."
        } else {
            Write-Host "$target is already in User PATH."
        }
    '
}

ARCH="$(detect_arch)"
TAG="$(fetch_release_tag)"
VER="${TAG#v}"

if is_truthy "$CLI_ONLY" && ! is_truthy "$EXPLICIT_FULL"; then
    ASSET_NAME="BootTime_${VER}_${ARCH}-cli.zip"
    MODE="cli"
else
    ASSET_NAME="BootTime_${VER}_${ARCH}-setup.exe"
    MODE="full"
fi

BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
TMPDIR_WORK="$(mktemp -d "${TMPDIR:-/tmp}/boottime-install.XXXXXX")"
SUMS_PATH="${TMPDIR_WORK}/SHA256SUMS.txt"
ASSET_PATH="${TMPDIR_WORK}/${ASSET_NAME}"

printf 'Downloading BootTime %s (%s)...\n' "$TAG" "$ARCH"
curl -fsSL -H 'User-Agent: BootTime-Installer' "${BASE_URL}/SHA256SUMS.txt" -o "$SUMS_PATH" \
    || die "Fail-closed: failed to download SHA256SUMS.txt from ${BASE_URL}/SHA256SUMS.txt."
curl -fsSL -H 'User-Agent: BootTime-Installer' "${BASE_URL}/${ASSET_NAME}" -o "$ASSET_PATH" \
    || die "Failed to download ${ASSET_NAME} from ${BASE_URL}/${ASSET_NAME}."

printf 'Verifying SHA-256 checksum for %s...\n' "$ASSET_NAME"
verify_sha256 "$SUMS_PATH" "$ASSET_NAME" "$ASSET_PATH"

if [ "$MODE" = "full" ]; then
    chmod +x "$ASSET_PATH" 2>/dev/null || true
    printf 'Launching BootTime setup installer (%s)...\n' "$ASSET_NAME"
    "$ASSET_PATH"
    printf 'BootTime %s installer finished.\n' "$TAG"
    exit 0
fi

[ -n "${LOCALAPPDATA:-}" ] || die "LOCALAPPDATA environment variable is not set."
LOCALAPPDATA_POSIX="$(to_posix_path "$LOCALAPPDATA")"
INSTALL_DIR_POSIX="${LOCALAPPDATA_POSIX}/BootTime/bin"
INSTALL_DIR_WIN="$(to_win_path "$INSTALL_DIR_POSIX")"
EXTRACT_DIR="${TMPDIR_WORK}/extracted"

mkdir -p "$INSTALL_DIR_POSIX" "$EXTRACT_DIR"

if command -v unzip >/dev/null 2>&1; then
    unzip -q "$ASSET_PATH" -d "$EXTRACT_DIR"
elif command -v powershell.exe >/dev/null 2>&1; then
    BOOTTIME_ZIP="$(to_win_path "$ASSET_PATH")" \
    BOOTTIME_DEST="$(to_win_path "$EXTRACT_DIR")" \
    powershell.exe -NoProfile -NonInteractive -Command \
        '$ErrorActionPreference = "Stop"; Expand-Archive -LiteralPath $env:BOOTTIME_ZIP -DestinationPath $env:BOOTTIME_DEST -Force'
else
    die "Either unzip or powershell.exe is required to extract ${ASSET_NAME}."
fi

EXTRACTED_EXE="$(find "$EXTRACT_DIR" -type f -name 'boottime.exe' | head -n 1)"
[ -n "$EXTRACTED_EXE" ] || die "Downloaded archive '${ASSET_NAME}' did not contain boottime.exe."

TARGET_EXE="${INSTALL_DIR_POSIX}/boottime.exe"
cp -f "$EXTRACTED_EXE" "$TARGET_EXE"
chmod +x "$TARGET_EXE" 2>/dev/null || true

EXTRACTED_ROOT="$(dirname "$EXTRACTED_EXE")"
for doc in README.md LICENSE; do
    if [ -f "${EXTRACTED_ROOT}/${doc}" ]; then
        cp -f "${EXTRACTED_ROOT}/${doc}" "${INSTALL_DIR_POSIX}/${doc}"
    fi
done
if [ -d "${EXTRACTED_ROOT}/skills" ]; then
    rm -rf "${INSTALL_DIR_POSIX}/skills"
    cp -R "${EXTRACTED_ROOT}/skills" "${INSTALL_DIR_POSIX}/skills"
fi

update_user_path "$INSTALL_DIR_WIN"

printf '\nInstalled BootTime %s CLI to: %s\n' "$TAG" "${INSTALL_DIR_WIN}\\boottime.exe"
printf 'Next steps:\n'
printf '  boottime --version      Verify installation (restart terminal if not found)\n'
printf '  boottime setup-acl      Optional: grant read-only Event Log access for non-elevated reads\n'
printf '  boottime --mcp          Run read-only stdio MCP server for AI agents\n'
printf '  Run install.sh without --cli to install the full desktop GUI.\n'
