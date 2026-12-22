#!/usr/bin/ash
# FloppaOS Dual Boot: runs inside the live system's start-up image, right before the live desktop starts, and
# puts the dual-boot files (/floppa-dualboot, from the second initrd the Windows app writes) on top of it.
# It takes the place of archiso's network-boot hook "archiso_pxe_common", which only matters for PXE starts, so
# the released ISO works unchanged. Only the running live system changes: the installer copies the read-only
# image, so none of these files reach the installed FloppaOS.
# SPDX-License-Identifier: GPL-3.0-or-later

run_latehook() {
    [ -d /floppa-dualboot ] || return 0
    cp -a /floppa-dualboot/. /sysroot/ || echo "ERROR: the dual-boot files could not be added"
}
