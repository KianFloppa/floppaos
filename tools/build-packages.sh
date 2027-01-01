#!/usr/bin/env bash
# Builds every package in packages/ and makes a pacman repository (floppaos.db) from them.
# Used by .github/workflows/packages.yml and iso.yml, in an archlinux:base-devel container, as root.
#
# Usage: tools/build-packages.sh <output folder> [cache folder]
#
# Two kinds of packages:
#  - FloppaOS's own (packages/floppaos-*): small; built every time, without installing dependencies
#    (they depend on each other, and pacman cannot install those from Arch's servers). Their few build
#    tools (librsvg, plymouth, grub and noto-fonts for floppaos-defaults, rust for floppaos-setup) are installed by the workflows' "Tools" step.
#    floppaos-fortnite downloads 250 MB, floppaos-fortnite-nvidia 700 MB, floppaos-theme-parts take minutes and rarely change: they are kept in the cache as well.
#  - Compiled third-party packages (every other folder, e.g. packages/calamares): their build dependencies
#    are installed with pacman, and the built package is kept in the cache folder under a fingerprint of
#    the package folder. The slow compile only happens again when that folder changes.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:?output folder}"
CACHE="${2:-}"
mkdir -p "${OUT}"
OUT="$(cd "${OUT}" && pwd)"

[ -z "${CACHE}" ] || { mkdir -p "${CACHE}"; CACHE="$(cd "${CACHE}" && pwd)"; chmod a+rx "${CACHE}"; }
[ "$(id -u)" = 0 ] || { echo "Run as root (in the build container)."; exit 1; }
id builder >/dev/null 2>&1 || useradd -m builder
# GitHub's file server says 503 for a minute now and then: wait for it instead of giving up after 3 tries
sed -i 's/--retry 3 --retry-delay 3/--retry 12 --retry-delay 15 --retry-all-errors/' /etc/makepkg.conf
# makepkg refuses to run as root; the builder user may install build dependencies with pacman.
echo 'builder ALL=(ALL) NOPASSWD: /usr/bin/pacman' > /etc/sudoers.d/floppaos-builder
chmod 440 /etc/sudoers.d/floppaos-builder
chown -R builder:builder "${ROOT}/packages"
git config --global --add safe.directory "${ROOT}"

# Copies the built packages from folder $1 to folder $2, without the separate debug-symbols packages that
# Arch's makepkg makes for compiled programs (about 50 MB for Calamares, not needed on FloppaOS).
copy_packages() {
  find "$1" -maxdepth 1 -name '*.pkg.tar.zst' ! -name '*-debug-*' -exec cp -t "$2/" {} +
}

fingerprint() {  # of the files git tracks in a package folder (so downloads and build output don't count)
  local more=()
  [ "$1" != floppaos-settings ] || more=(packages/floppaos-sound/ui packages/floppaos-clock/ui)   # its pages Sound and Clock
  [ "$1" != floppaos-setup ] || more=(packages/floppaos-fetch/core/src/picture.rs)   # icon-color.rs reads pictures with it
  [ "$1" != floppaos-theme-parts ] || more=(look/fluent-build.sh look/parts-build.sh look/calm-box.py look/fetch-parts.sh look/fluent-system-icons.txt look/assets CREDITS.md
    tools/icon-audit.py tools/icon-own-apps.py)   # it is built from these, not from the rest of look/
  git -C "${ROOT}" ls-files -s -- "packages/$1" "${more[@]}" | sha256sum | cut -c1-16
}

keep_build() {  # puts the build of this round into the cache, in place of older ones
  [ -n "${kept}" ] || return 0
  mkdir -p "${kept}"
  copy_packages "${dir}" "${kept}"
  find "${CACHE}" -mindepth 1 -maxdepth 1 -type d -name "${name}-*" ! -path "${kept}" -exec rm -rf {} +
}

# Where the downloads of a package are kept between runs: a folder of its own for each list of files and checksums, so a new
# version never meets an old file of the same name. Nothing is kept for files without a checksum.
sources() {
  export SRCDEST="${dir%/}"
  [ -n "${CACHE}" ] || return 0
  local list
  list="$(cd "${dir}" && sudo -u builder makepkg --printsrcinfo | grep -E '^\s*(source|[a-z0-9]+sums)' || true)"
  if ! grep -q '://' <<<"${list}" || grep -q SKIP <<<"${list}"; then return 0; fi
  SRCDEST="${CACHE}/sources/${name}-$(sha256sum <<<"${list}" | cut -c1-16)"
  mkdir -p "${SRCDEST}"; chown builder "${SRCDEST}"
  # local files of the package are looked for next to the PKGBUILD first
  find "${CACHE}/sources" -mindepth 1 -maxdepth 1 -type d -name "${name}-????????????????" ! -path "${SRCDEST}" -exec rm -rf {} +
}

for dir in "${ROOT}"/packages/*/; do
  name="$(basename "${dir}")"
  if [ "${name}" = floppaos-keyring ] && [ ! -s "${ROOT}/keyring/floppaos.gpg" ]; then
    echo "floppaos-keyring: skipped, there is no signing key yet (keyring/README.md)"
    continue
  fi
  # Floppa Desktop's window manager is not published: measured, it brings nothing (docs/parts/wm.md)
  [ "${name}" != floppaos-wm ] || continue
  # Our build of AMD's driver is paused: not worth a build and a check for every new Mesa (docs/graphics-driver.md)
  [ "${name}" != floppaos-radv ] || continue
  echo "::group::${name}"
  if [ "${name}" = floppaos-radv ]; then
    # AMD's driver, built twice and measured: 25 minutes, so it is kept until the folder or Arch's version changes. When it does not build or is
    # not faster, the others still publish, and PCs that have it go back to Arch's driver by themselves (packages/floppaos-radv/choose).
    key="$(fingerprint "${name}")-$(pacman -Si extra/vulkan-radeon | sed -n 's/^Version *: *//p' | tail -n 1 | tr -c 'A-Za-z0-9.\n' _)"
    kept="${CACHE:+${CACHE}/${name}-${key}}"
    if [ -n "${kept}" ] && compgen -G "${kept}/*.pkg.tar.zst" >/dev/null; then
      echo "${name}: using the kept build (${key})"; copy_packages "${kept}" "${OUT}"
    elif (cd "${dir}" && sudo -u builder makepkg --force --syncdeps --noconfirm); then
      copy_packages "${dir}" "${OUT}"; keep_build
    else
      echo "::warning::${name} did not build"
    fi
  elif [ "${name}" = floppaos-taskbar ] || [ "${name}" = floppaos-settings ]; then
    # Compiles against KDE's development files, so it needs its dependencies installed. If a new Plasma breaks it,
    # the other packages still publish and PCs keep KDE's own taskbar.
    # Kept until the folder or KDE's version changes: compiling it takes a minute.
    kde=plasma-desktop; [ "${name}" != floppaos-settings ] || kde=systemsettings
    key="$(fingerprint "${name}")-$(pacman -Si "${kde}" | sed -n 's/^Version *: *//p' | tail -n 1 | tr -c 'A-Za-z0-9.\n' _)"
    kept="${CACHE:+${CACHE}/${name}-${key}}"
    if [ -n "${kept}" ] && compgen -G "${kept}/*.pkg.tar.zst" >/dev/null; then
      echo "${name}: using the kept build (${key})"
      copy_packages "${kept}" "${OUT}"
    elif { [ "${name}" != floppaos-settings ] || pacman -S --needed --noconfirm systemsettings git cmake extra-cmake-modules python wireplumber pipewire-audio >/dev/null; } &&
      { [ "${name}" != floppaos-taskbar ] || pacman -S --needed --noconfirm plasma-desktop plasma-workspace libplasma git cmake extra-cmake-modules python >/dev/null; } &&
      (cd "${dir}" && sudo -u builder makepkg --force --nodeps --noconfirm); then
      copy_packages "${dir}" "${OUT}"
      keep_build
    else
      echo "::warning::${name} did not build"
    fi
  elif [[ "${name}" == floppaos-* && "${name}" != floppaos-theme-parts && "${name}" != floppaos-sound && "${name}" != floppaos-network && "${name}" != floppaos-bluetooth && "${name}" != floppaos-player && "${name}" != floppaos-clock && "${name}" != floppaos-notifications && "${name}" != floppaos-tasks && "${name}" != floppaos-tray && "${name}" != floppaos-clipboard && "${name}" != floppaos-drives && "${name}" != floppaos-power && "${name}" != floppaos-desktop && "${name}" != floppaos-startmenu && "${name}" != floppaos-fortnite* ]]; then
    sources
    (cd "${dir}" && sudo -u builder SRCDEST="${SRCDEST}" makepkg --force --nodeps --noconfirm)
    copy_packages "${dir}" "${OUT}"
  else
    key="$(fingerprint "${name}")"
    cached="${CACHE:+${CACHE}/${name}-${key}}"
    if [ -n "${cached}" ] && compgen -G "${cached}/*.pkg.tar.zst" >/dev/null; then
      echo "${name}: using the cached build (fingerprint ${key})"
      copy_packages "${cached}" "${OUT}"
    else
      echo "${name}: compiling (fingerprint ${key}, not in the cache)"
      [ "${name}" != floppaos-sound ] || pacman -S --needed --noconfirm rust cmake qt6-declarative libpulse >/dev/null
      [[ "${name}" != floppaos-network && "${name}" != floppaos-bluetooth && "${name}" != floppaos-player ]] || pacman -S --needed --noconfirm rust cmake qt6-declarative dbus >/dev/null
      [ "${name}" != floppaos-clock ] || pacman -S --needed --noconfirm rust cmake extra-cmake-modules qt6-declarative kdeclarative kio kservice kcoreaddons >/dev/null
      [ "${name}" != floppaos-notifications ] || pacman -S --needed --noconfirm rust cmake qt6-declarative dbus extra-cmake-modules kwindowsystem kglobalaccel kio >/dev/null
      # Floppa Desktop
      [[ "${name}" != floppaos-tasks && "${name}" != floppaos-tray && "${name}" != floppaos-clipboard && "${name}" != floppaos-drives && "${name}" != floppaos-power && "${name}" != floppaos-desktop && "${name}" != floppaos-startmenu ]] ||
        pacman -S --needed --noconfirm rust cmake extra-cmake-modules dbus qt6-declarative kirigami kio kservice kconfig kcoreaddons kcmutils kglobalaccel knotifications kwindowsystem kdeclarative libplasma plasma-workspace kpipewire wayland plasma-wayland-protocols >/dev/null
      deps=--syncdeps; [[ "${name}" != floppaos-sound && "${name}" != floppaos-network && "${name}" != floppaos-bluetooth && "${name}" != floppaos-player && "${name}" != floppaos-clock && "${name}" != floppaos-notifications && "${name}" != floppaos-tasks && "${name}" != floppaos-tray && "${name}" != floppaos-clipboard && "${name}" != floppaos-drives && "${name}" != floppaos-power && "${name}" != floppaos-desktop && "${name}" != floppaos-startmenu && "${name}" != floppaos-theme-parts && "${name}" != floppaos-fortnite* ]] || deps=--nodeps
      (cd "${dir}" && sudo -u builder makepkg --force "${deps}" --noconfirm)
      copy_packages "${dir}" "${OUT}"
      kept="${cached}"
      keep_build
    fi
  fi
  echo "::endgroup::"
done

cd "${OUT}"
repo-add --quiet floppaos.db.tar.gz ./*.pkg.tar.zst
ls -la "${OUT}"
