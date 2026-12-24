#!/usr/bin/env python3
# Prints {cluster: file record} of all one-cluster files on an NTFS drive (scattered.sh). SPDX-License-Identifier: GPL-3.0-or-later
"""Reads NTFS's file table (MFT) straight from the drive: where files lie."""
import os, struct

def runs(rec, a):
    """The pieces of a non-resident attribute at offset a: [(vcn, lcn or None, length)]"""
    p, end = a + struct.unpack_from("<H", rec, a + 32)[0], a + struct.unpack_from("<I", rec, a + 4)[0]
    vcn, lcn, found = struct.unpack_from("<Q", rec, a + 16)[0], 0, []
    while p < end and rec[p]:
        n, o = rec[p] & 15, rec[p] >> 4
        length = int.from_bytes(rec[p + 1:p + 1 + n], "little")
        if o:
            lcn += int.from_bytes(rec[p + 1 + n:p + 1 + n + o], "little", signed=True)
        found.append((vcn, lcn if o else None, length))
        vcn += length
        p += 1 + n + o
    return found

def attributes(rec):
    a = struct.unpack_from("<H", rec, 20)[0]
    while a + 8 <= len(rec):
        kind, size = struct.unpack_from("<II", rec, a)
        if kind == 0xffffffff or size < 16:
            return
        yield kind, a
        a += size

def fixed(rec, sector=512):
    """The record with the last two bytes of each sector put back, or None if it isn't one"""
    if rec[:4] != b"FILE":
        return None
    at, count = struct.unpack_from("<HH", rec, 4)
    rec = bytearray(rec)
    for i in range(1, count):
        e = i * sector
        if e > len(rec): break
        if rec[e - 2:e] != rec[at:at + 2]:
            return None
        rec[e - 2:e] = rec[at + 2 * i:at + 2 * i + 2]
    return rec

def records(node):
    """(number, record) of every file record in use"""
    fd = os.open(node, os.O_RDONLY)
    try:
        boot = os.pread(fd, 512, 0)
        assert boot[3:11] == b"NTFS    "
        sector = struct.unpack_from("<H", boot, 11)[0]
        spc = boot[13] if boot[13] < 129 else 1 << (256 - boot[13])
        cluster = sector * spc
        r = struct.unpack_from("<b", boot, 64)[0]
        size = r * cluster if r > 0 else 1 << -r
        first = fixed(os.pread(fd, size, struct.unpack_from("<Q", boot, 48)[0] * cluster))
        table = [x for k, a in attributes(first) if k == 0x80 for x in runs(first, a)]
        # a table in very many pieces lists the rest of them in further records (attribute list): not needed so far
        whole = max(struct.unpack_from("<Q", first, a + 40)[0] for k, a in attributes(first) if k == 0x80)
        yield -1, cluster
        if sum(l for _, _, l in table) * cluster < whole:
            raise ValueError("file table in more than one record")
        n = 0
        for _, lcn, length in table:
            at, end = lcn * cluster, (lcn + length) * cluster
            while at < end:
                block = os.pread(fd, min(end - at, 4 << 20), at)
                if not block: return
                at += len(block)
                for i in range(0, len(block), size):
                    if block[i:i + 4] == b"FILE" and block[i + 22] & 1:
                        rec = fixed(block[i:i + size])
                        if rec: yield n, rec
                    n += 1
    finally:
        os.close(fd)

if __name__ == "__main__":
    import json, sys
    at = {}
    for n, rec in records(sys.argv[1]):
        for kind, a in attributes(rec) if n >= 0 else ():
            if kind == 0x80 and rec[a + 8]:
                at.update({lcn: n for _, lcn, length in runs(rec, a) if length == 1 and lcn})
    json.dump(at, sys.stdout)
