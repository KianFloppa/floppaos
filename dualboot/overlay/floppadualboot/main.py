#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""FloppaOS Dual Boot, installer step "floppadualboot": use exactly the partition the Windows app prepared.

It replaces Calamares' disk page and disk step, so the installer has no "Erase disk" button and never changes a
partition table. The Windows app passes three values on the kernel command line:

    floppaos.root=<PARTUUID>   the empty partition made for FloppaOS
    floppaos.size=<bytes>      its exact size
    floppaos.esp=<PARTUUID>    the EFI partition Windows starts from (mounted, never formatted)

The only thing written here is a new ext4 file system on that one partition, and only when everything matches:
partition id, size, "Linux" partition type, not mounted, and empty or ext4 from an earlier try. Anything else
stops the installation before the disk is touched.
"""
import os
import re
import subprocess

import libcalamares

LINUX_TYPE = "0fc63daf-8483-4772-8e79-3d69d8477de4"
ESP_TYPE = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"
UUID = re.compile(r"^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$")
MIN_BYTES = 20 * 1024 ** 3


class Refused(Exception):
    pass


def pretty_name():
    return "Preparing the FloppaOS partition"


def parse_cmdline(text):
    values = {}
    for word in text.split():
        if word.startswith("floppaos.") and "=" in word:
            key, _, value = word[len("floppaos."):].partition("=")
            values[key] = value.lower()
    for key in ("root", "esp"):
        if not UUID.match(values.get(key, "")):
            raise Refused("The Windows app did not say which partition to use ({}).".format(key))
    if not values.get("size", "").isdigit():
        raise Refused("The Windows app did not say how big the partition is.")
    if values["root"] == values["esp"]:
        raise Refused("The FloppaOS partition and the EFI partition are the same.")
    return values["root"], int(values["size"]), values["esp"]


def probe(device):
    """What is on the partition now (blkid reads the disk itself, not its cache)."""
    result = subprocess.run(["blkid", "-p", "-o", "export", device], stdout=subprocess.PIPE,
                            stderr=subprocess.DEVNULL, text=True, timeout=60)
    if result.returncode not in (0, 2):  # 2: nothing recognised; 8: contradicting signatures
        raise Refused("{} has contents that could not be identified.".format(device))
    return dict(line.split("=", 1) for line in result.stdout.splitlines() if "=" in line)


def size_of(device):
    return int(subprocess.run(["blockdev", "--getsize64", device], stdout=subprocess.PIPE, text=True,
                              check=True, timeout=60).stdout)


def in_use(device):
    result = subprocess.run(["lsblk", "-nro", "MOUNTPOINTS", device], stdout=subprocess.PIPE, text=True,
                            check=True, timeout=60)
    return bool(result.stdout.strip())


def find(partuuid):
    link = "/dev/disk/by-partuuid/" + partuuid
    if not os.path.exists(link):
        raise Refused("The partition {} is not there.".format(partuuid))
    return os.path.realpath(link)


def check_root(info, actual_size, wanted_size, used):
    if info.get("PART_ENTRY_TYPE", "").lower() != LINUX_TYPE:
        raise Refused("The partition is not marked as a Linux partition.")
    if actual_size != wanted_size:
        raise Refused("The partition has a different size than the Windows app made.")
    if actual_size < MIN_BYTES:
        raise Refused("The partition is smaller than 20 GB.")
    if used:
        raise Refused("The partition is in use.")
    if info.get("TYPE", "ext4") != "ext4" or "PTTYPE" in info:
        raise Refused("The partition is not empty.")


def check_esp(info):
    if info.get("PART_ENTRY_TYPE", "").lower() != ESP_TYPE or info.get("TYPE") != "vfat":
        raise Refused("The EFI partition Windows starts from was not found.")


def run():
    try:
        if not os.path.isdir("/sys/firmware/efi/efivars"):
            raise Refused("This PC was not started in UEFI mode.")
        with open("/proc/cmdline", encoding="utf-8") as f:
            root_id, size, esp_id = parse_cmdline(f.read())
        root, esp = find(root_id), find(esp_id)
        esp_info = probe(esp)
        check_esp(esp_info)
        check_root(probe(root), size_of(root), size, in_use(root))
    except Refused as e:
        return ("FloppaOS was not installed", "{} Nothing on the disk was changed.".format(e))
    except (OSError, subprocess.SubprocessError, ValueError) as e:
        return ("FloppaOS was not installed", "The disk could not be checked: {}. Nothing on it was changed.".format(e))

    libcalamares.utils.debug("floppadualboot: root {} esp {}".format(root, esp))
    try:
        subprocess.run(["mkfs.ext4", "-q", "-F", "-L", "FloppaOS", root], check=True, timeout=1800,
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        subprocess.run(["udevadm", "settle"], check=False, timeout=60)
        uuid = probe(root)["UUID"]
    except (OSError, subprocess.SubprocessError, KeyError, Refused) as e:
        return ("FloppaOS was not installed", "The FloppaOS partition could not be formatted: {}".format(e))

    # What Calamares' own disk step would have stored for the steps after it (mount, fstab, bootloader ...)
    storage = libcalamares.globalstorage
    storage.insert("firmwareType", "efi")
    storage.insert("efiSystemPartition", "/boot/efi")
    storage.insert("partitions", [
        {"device": root, "mountPoint": "/", "fs": "ext4", "fsName": "ext4", "uuid": uuid,
         "partuuid": root_id, "claimed": True},
        {"device": esp, "mountPoint": "/boot/efi", "fs": "fat32", "fsName": "fat32",
         "uuid": esp_info["UUID"], "partuuid": esp_id, "claimed": False},
    ])
    return None
