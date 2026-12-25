#!/bin/bash
# Test of floppaos-amd with a stand-in Steam folder. "real": also downloads the real GE-Proton. SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
app="$(cd "$(dirname "$0")" && pwd)/floppaos-amd"; export HOME="$(mktemp -d)"; unset XDG_CONFIG_HOME; S="$HOME/.local/share/Steam"
mkdir -p "$S/config"
printf 'GPU0:\n\tdeviceName = AMD Radeon RX 9060 XT (RADV GFX1200)\n\tdeviceType = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU\n\tdriverInfo = Mesa 26.3.3-arch1.1\n\tVK_AMD_anti_lag : extension revision 1\nGPU1:\n\tdeviceName = AMD Ryzen 5 (RADV RAPHAEL_MENDOCINO)\n\tdeviceType = PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU\n' > "$HOME/vk"; export FLOPPAOS_VULKANINFO="$HOME/vk"
printf '"InstallConfigStore"\n{\n\t"Software"\n\t{\n\t\t"Valve"\n\t\t{\n\t\t\t"Steam"\n\t\t\t{\n\t\t\t\t"path"\t\t"C:\\\\\\\\x \\"y\\""\n\t\t\t\t"CompatToolMapping"\n\t\t\t\t{\n\t\t\t\t\t"0"\n\t\t\t\t\t{\n\t\t\t\t\t\t"name"\t\t"proton_experimental"\n\t\t\t\t\t\t"config"\t\t""\n\t\t\t\t\t\t"priority"\t\t"75"\n\t\t\t\t\t}\n\t\t\t\t\t"2073850"\n\t\t\t\t\t{\n\t\t\t\t\t\t"name"\t\t"proton_11"\n\t\t\t\t\t\t"config"\t\t""\n\t\t\t\t\t\t"priority"\t\t"250"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n' > "$S/config/config.vdf"
cp "$S/config/config.vdf" "$HOME/before"
if [ "${1:-}" != real ]; then   # a small stand-in for GE-Proton
  mkdir -p "$HOME/w/GE-Proton99-1"; printf '"compatibilitytools"\n{\n  "compat_tools"\n  {\n    "GE-Proton99-1" // name\n    {\n      "install_path" "."\n      "display_name" "GE-Proton99-1"\n      "from_oslist"  "windows"\n      "to_oslist"    "linux"\n    }\n  }\n}\n' > "$HOME/w/GE-Proton99-1/compatibilitytool.vdf"; echo x > "$HOME/w/GE-Proton99-1/proton"
  tar -C "$HOME/w" -czf "$HOME/GE-Proton99-1.tar.gz" GE-Proton99-1; (cd "$HOME"; sha512sum GE-Proton99-1.tar.gz > GE-Proton99-1.sha512sum)
  printf '{"tag_name":"GE-Proton99-1","assets":[{"name":"GE-Proton99-1.tar.gz","browser_download_url":"file://%s/GE-Proton99-1.tar.gz"},{"name":"GE-Proton99-1.sha512sum","browser_download_url":"file://%s/GE-Proton99-1.sha512sum"}]}' "$HOME" "$HOME" > "$HOME/api"
  sed "s|^API = .*|API = \"file://$HOME/api\"|; s|^SPACE = .*|SPACE = 0|" "$app" > "$HOME/app"; app="$HOME/app"
fi
run() { python3 "$app" "$@"; }
run --status; run --on | grep -v Downloading; run --status
grep -A2 '"0"' "$S/config/config.vdf" | grep -q FloppaOS-GE-Proton && echo "ok all games"
grep -A2 '"2073850"' "$S/config/config.vdf" | grep -q proton_11 && echo "ok own choice kept"
T="$S/compatibilitytools.d/FloppaOS-GE-Proton"; cat "$T/compatibilitytool.vdf" "$HOME/.config/environment.d/60-floppaos-fsr.conf"; test -e "$T/proton"; ls -A "$S/compatibilitytools.d"; du -sh "$T"
run --update
if [ "${1:-}" != real ]; then   # a damaged download must leave the old one in place
  sed -i 's/99-1"/99-2"/' "$HOME/api"; echo broken >> "$HOME/GE-Proton99-1.tar.gz"
  if run --update; then echo "FAIL damaged download accepted"; exit 1; fi
  test "$(cat "$T/floppaos-version")" = GE-Proton99-1 && echo "ok damaged download refused"
fi
run --off; run --status
python3 - "$app" "$HOME/before" "$S/config/config.vdf" <<'P'
import sys, importlib.util, importlib.machinery
l = importlib.machinery.SourceFileLoader("a", sys.argv[1]); a = importlib.util.module_from_spec(importlib.util.spec_from_loader("a", l)); l.exec_module(a)
s = lambda f: sorted(map(str, a.mapping(a.vdf_read(open(f).read())))); assert s(sys.argv[2]) == s(sys.argv[3]); line = lambda f: next(l.strip() for l in open(f) if "path" in l); assert line(sys.argv[2]) == line(sys.argv[3]); print("ok Steam's file is as before")
P
test ! -e "$T" && test ! -e "$HOME/.config/environment.d/60-floppaos-fsr.conf" && echo "ok all gone again"
# the list of games
G="$S/steamapps"; mk() { mkdir -p "$G/common/$2" ; printf '"AppState"\n{\n"appid" "%s"\n"name" "%s"\n"installdir" "%s"\n}\n' "$1" "$2" "$2" > "$G/appmanifest_$1.acf"; shift 2; for f in "$@"; do touch "$G/common/$n/$f"; done; }
n="THE FINALS"; mk 2073850 "$n" Discovery.exe amd_fidelityfx_dx12.dll; n="Old One"; mk 11 "$n" a.exe ffx_fsr2_api_x64.dll; n="Tux Racer"; mk 12 "$n" tux.x86_64; n="No Scaler"; mk 13 "$n" b.exe; n="Four"; mk 14 "$n" c.exe amd_fidelityfx_upscaler_dx12.dll; n="Proton 11.0"; mk 15 "$n" x.exe
has() { run --status | grep -qF "$1" && echo "ok $1" || { echo "FAIL $1"; run --status; exit 1; }; }
has "THE FINALS: Comes with FSR 3.1. Turn on"; has "Old One: Only has FSR 2"; has "Tux Racer: Linux version"; has "No Scaler: no FSR found"; run --status | grep -q "Proton 11.0:" && { echo "FAIL tool listed"; exit 1; }
if [ "${1:-}" != real ]; then
  sed -i 's/99-2"/99-1"/' "$HOME/api"; tar -C "$HOME/w" -czf "$HOME/GE-Proton99-1.tar.gz" GE-Proton99-1; (cd "$HOME"; sha512sum GE-Proton99-1.tar.gz > GE-Proton99-1.sha512sum); run --on >/dev/null
  has "THE FINALS: Stays on its own FSR 3.1"; has "Four: Gets set up for FSR 4"
  P="$G/compatdata/14/pfx/drive_c/windows/system32"; mkdir -p "$P"; touch "$P/amdxcffx64.dll"; has "Four: Set up for FSR 4"
  # the text on the screen: in GE-Proton's own settings file, kept over updates; the variable of 0.4.4 is moved there
  U="$T/user_settings.py"; E="$HOME/.config/environment.d/60-floppaos-fsr.conf"
  is() { python3 -c "import runpy,sys; u=runpy.run_path(sys.argv[1])['user_settings']; assert u=={'PROTON_FSR4_UPGRADE':'1','PROTON_FSR4_INDICATOR':sys.argv[2]},u" "$U" "$1" && echo "ok text on screen $2"; }
  is 0 "off at first"; rm "$U" "$HOME/.config/floppaos-amd.json"; echo PROTON_FSR4_INDICATOR=1 >> "$E"; run --status >/dev/null; is 1 "moved from 0.4.4"
  grep -q INDICATOR "$E" && { echo "FAIL still in the session"; exit 1; }
  echo old > "$T/floppaos-version"; run --update | tail -1; is 1 "kept after an update"
  python3 - "$app" <<'P'
import sys, os, importlib.util, importlib.machinery
l = importlib.machinery.SourceFileLoader("a", sys.argv[1]); a = importlib.util.module_from_spec(importlib.util.spec_from_loader("a", l)); l.exec_module(a)
a.set_mark(False); os.environ["PROTON_FSR4_INDICATOR"] = "1"; assert a.waiting(); del os.environ["PROTON_FSR4_INDICATOR"]; assert not a.waiting()
P
  is 0 "switched off"
fi
# NVIDIA: what the page says in every state
printf '#!/bin/sh\necho "$CARD"\n' > "$HOME/nv"; chmod +x "$HOME/nv"; export FLOPPAOS_NVIDIA="$HOME/nv"
printf 'GPU0:\n\tdeviceName = AMD Ryzen 5 (RADV RAPHAEL_MENDOCINO)\n\tdriverInfo = Mesa 26.3.3\nGPU1:\n\tdeviceName = NVIDIA GeForce RTX 4060\n\tdriverID = DRIVER_ID_NVIDIA_PROPRIETARY\n\tdriverInfo = 620.85.02\n' > "$HOME/vkn"
says() { if CARD="$2" FLOPPAOS_VULKANINFO="$HOME/$3" run --status | grep -q "$4"; then echo "ok $1"; else echo "FAIL $1"; CARD="$2" FLOPPAOS_VULKANINFO="$HOME/$3" run --status; exit 1; fi; }
says "NVIDIA running" "new 2882" vkn "Driver: NVIDIA 620.85.02"; says "NVIDIA name" "new 2882" vkn "Graphics card: NVIDIA GeForce RTX 4060"
says "NVIDIA too old" "old 1b80" vk "no longer supports"; says "NVIDIA without a driver" "new 2882" vk "Not installed yet\|not running yet"; says "AMD stays AMD" none vk "RX 9060 XT"
