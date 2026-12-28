#!/usr/bin/env bash
# FloppaOS Setup Pack: the FloppaOS PC check (read-only hardware report) in the start menu of the current user.
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DATA="${HOME}/.local/share/floppaos"
APPS="${HOME}/.local/share/applications"

command -v python3 >/dev/null || { echo "python3 is needed for the FloppaOS PC check."; exit 1; }
mkdir -p "${DATA}" "${APPS}"
# Floppa Setup, which only offered the Floppa Launcher, came with versions before 0.6.41
rm -f "${APPS}/floppa-setup.desktop" "${HOME}/.config/autostart/floppa-setup.desktop" "${DATA}/floppa-setup.py"

ICON="applications-games"
[ -f "${HOME}/.local/share/icons/hicolor/scalable/apps/floppaos.svg" ] && ICON="floppaos"
cp -f "${DIR}/../pc-check/floppaos-pc-check.py" "${DATA}/floppaos-pc-check.py"
chmod +x "${DATA}/floppaos-pc-check.py"
sed -e "s|^Exec=.*|Exec=python3 \"${DATA}/floppaos-pc-check.py\"|" -e "s|^Icon=.*|Icon=${ICON}|" \
  "${DIR}/../pc-check/floppaos-pc-check.desktop" > "${APPS}/floppaos-pc-check.desktop"
echo "FloppaOS PC check installed (start menu)."
