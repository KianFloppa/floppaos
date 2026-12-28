#!/usr/bin/env bash
# FloppaOS Setup Pack: remove the PC check for the current user (and Floppa Setup from older versions).
# The Floppa Launcher and the games stay installed; remove those in the launcher's own settings.
set -euo pipefail
rm -f "${HOME}/.local/share/applications/floppa-setup.desktop" \
      "${HOME}/.config/autostart/floppa-setup.desktop" \
      "${HOME}/.local/share/floppaos/floppa-setup.py" \
      "${HOME}/.local/share/applications/floppaos-pc-check.desktop" \
      "${HOME}/.local/share/floppaos/floppaos-pc-check.py"
echo "FloppaOS PC check removed."
