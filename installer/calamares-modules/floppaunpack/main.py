#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""FloppaOS installer step "floppaunpack": put the system on the disk, fast.

Calamares' own unpackfs step copies the mounted image file by file with rsync, on one processor core. The image
has almost 200,000 files, so that is the slowest part of an installation. unsquashfs unpacks the same read-only
image directly with every core (all of it in 8 seconds on two cores, 2026-12-22). The result is the same: the untouched
image, with owners, permissions and capabilities.
"""
import os
import subprocess
import tempfile

import libcalamares

# In RAM when the live system copied itself there, otherwise on the USB stick or installer partition
IMAGES = ("/run/archiso/copytoram/airootfs.sfs", "/run/archiso/bootmnt/arch/x86_64/airootfs.sfs")
# Mounted from the live system or the EFI partition, empty in the image
SKIP = ("dev", "proc", "sys", "run", "boot/efi")
# The driver files for NVIDIA cards (465 MB), installed and deleted again by the step "Preparing FloppaOS" (target-cleanup)
NVIDIA = "usr/share/floppaos/nvidia"


def wants_nvidia():
    """Is there a card that driver is for? When that is not clear, the files are copied."""
    try:
        r = subprocess.run(["/usr/lib/floppaos/nvidia-driver", "--card"], capture_output=True, text=True, timeout=20)
        return r.returncode != 0 or r.stdout.startswith("new")
    except (OSError, subprocess.TimeoutExpired):
        return True


def pretty_name():
    return "Copying FloppaOS to the disk"


def run():
    root = libcalamares.globalstorage.value("rootMountPoint")
    if not root or not os.path.ismount(root):
        return ("FloppaOS could not be copied", "The new system's partition is not mounted.")
    image = next((i for i in IMAGES if os.path.isfile(i)), None)
    if image is None:
        return ("FloppaOS could not be copied", "The system image was not found.")
    for folder in SKIP:
        os.makedirs(os.path.join(root, folder), exist_ok=True)

    skip = SKIP if wants_nvidia() else (*SKIP, NVIDIA)
    command = ["unsquashfs", "-f", "-percentage", "-d", root, "-excludes", image, *skip]
    with tempfile.TemporaryFile("w+") as errors:
        with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=errors, text=True) as process:
            for line in process.stdout:
                if line.strip().isdigit():
                    libcalamares.job.setprogress(min(int(line), 100) / 100)
        errors.seek(0)
        text = errors.read()[-2000:]
    if process.returncode != 0:
        libcalamares.utils.warning("floppaunpack: unsquashfs ended with {}: {}".format(process.returncode, text))
        return ("FloppaOS could not be copied", "Unpacking the system image failed:\n" + text)
    return None
