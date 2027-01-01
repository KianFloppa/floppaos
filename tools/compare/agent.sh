#!/bin/bash
# The same small helper in both systems: runs what compare.py sends through the virtual cable, as root. Waiting costs nothing.
# SPDX-License-Identifier: GPL-3.0-or-later
port=/dev/virtio-ports/compare.0
until [ -e $port ]; do sleep .2; done
exec 3<>$port
read -r up _ </proc/uptime; echo "hello $up" >&3
while read -r line <&3; do out=$(base64 -d <<<"$line" | bash 2>&1 | base64 -w0); echo "=$out" >&3; done
