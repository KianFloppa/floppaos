#!/bin/bash
# Floppa Desktop's lab: builds packages of ours, starts a real Plasma without a screen that has the layout of a user of KDE's parts, changes over,
# breaks every part on purpose and goes back (test.sh). Needs Docker and an image with Plasma (IMAGE, "fdlab").
#   tools/desktoplab/lab.sh OUT PACKAGE ...      floppaos-tray=/path/to/worktree, or ~tray: a stand-in for a part that is not there yet
#   QUICK=1: without the numbers. SHOT=1: only starts it and leaves it running. SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"; out="$(realpath -m "$1")"; shift
name="${NAME:-desktoplab}"; parts=(); pretend=(); mkdir -p "$out/packages"; rm -f "$out"/packages/*; mounts=(); build=(floppaos-desktop-switch)
for a in "$@"; do
  case $a in
    '~'*) pretend+=("${a#\~}"); parts+=("${a#\~}") ;;
    *) build+=("${a%%=*}"); mounts+=(-v "$(realpath "${a#*=}"):/from/${a%%=*}:ro"); parts+=("${a#floppaos-}"); parts[-1]="${parts[-1]%%=*}"; [ "${parts[-1]}" != power ] || parts+=(keyboard) ;;
  esac
done
mounts+=(-v "$repo:/from/floppaos-desktop-switch:ro")
docker rm -f "$name" >/dev/null 2>&1 || true
# shellcheck disable=SC2086
docker run -d --name "$name" ${DOCKER_MORE:-} --privileged --cgroupns=private --tmpfs /run --tmpfs /tmp:exec -e container=docker -v "$repo:/repo:ro" -v "$out:/out" "${mounts[@]}" "${IMAGE:-fdlab}" /repo/tools/desktoplab/boot.sh "$name" >/dev/null
[ -n "${KEEP:-}" ] || trap 'docker rm -f "$name" >/dev/null 2>&1' EXIT
sleep 5; docker exec "$name" loginctl enable-linger b
for p in "${build[@]}"; do
  echo "building $p"
  docker exec "$name" bash -c "cp -r /from/$p/packages/$p /home/b/$p && rm -rf /home/b/$p/{pkg,src,core/target} && chown -R b /home/b/$p && cd /home/b/$p && runuser -u b -- env https_proxy=${https_proxy:-} CARGO_HTTP_CAINFO=/etc/ssl/certs/ca-certificates.crt makepkg -f --nodeps --noconfirm >/tmp/$p.log 2>&1 && cp *.pkg.tar.zst /out/packages/ || { tail -30 /tmp/$p.log; exit 1; }"
done
docker exec -e PRETEND="${pretend[*]:-}" -e QUICK="${QUICK:-}" "$name" /repo/tools/desktoplab/test.sh "${parts[@]}" 2>&1 | tee "$out/result.txt"
exit "${PIPESTATUS[0]}"
