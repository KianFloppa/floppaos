#!/usr/bin/env bash
# FloppaOS Setup Pack (Release A): run on a normal CachyOS (or other KDE Plasma 6) install.
# Installs the FloppaOS look and the PC check for the current user. No admin rights needed.
# Undo with ./uninstall.sh
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

bash "${DIR}/look/install.sh"
bash "${DIR}/setup/install.sh"
echo "FloppaOS Setup Pack $(cat "${DIR}/VERSION" 2>/dev/null || echo "") installed."
echo "Optional, needs your password: a black login screen too: sudo ${DIR}/look/login-screen.sh"
