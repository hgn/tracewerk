#!/usr/bin/env bash
set -euo pipefail

PREFIX="${HOME}/.local"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --prefix)
            if [[ $# -lt 2 ]]; then
                echo "error: --prefix requires a directory argument" >&2
                exit 2
            fi
            PREFIX="$2"
            shift 2
            ;;
        --prefix=*)
            PREFIX="${1#--prefix=}"
            shift
            ;;
        -h|--help)
            echo "Usage: install-linux.sh [--prefix DIR]"
            exit 0
            ;;
        *)
            echo "error: unknown option: $1" >&2
            exit 2
            ;;
    esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

APP_DIR="${PREFIX}/share/applications"
ICON_DIR="${PREFIX}/share/icons/hicolor/scalable/apps"

mkdir -p "${APP_DIR}" "${ICON_DIR}"
install -m 0644 "${CRATE_DIR}/assets/desktop/tracewerk.desktop" "${APP_DIR}/tracewerk.desktop"
install -m 0644 "${CRATE_DIR}/assets/logo/tracewerk-app-icon-light.svg" "${ICON_DIR}/tracewerk-app-icon-light.svg"
install -m 0644 "${CRATE_DIR}/assets/logo/tracewerk-app-icon-dark.svg" "${ICON_DIR}/tracewerk-app-icon-dark.svg"
