# SPDX-License-Identifier: GPL-3.0-or-later
"""The line at the bottom of FloppaOS's own windows: who made it, which version, from when."""
from pathlib import Path


def line():
    def read(name):
        try:
            return (Path("/usr/share/floppaos") / name).read_text().strip()
        except OSError:
            return ""
    version, date = read("version"), read("updated")
    return " | ".join(["Made by KianFloppa for FloppaOS"] + [f"Version {version}"] * bool(version) + [f"Last updated {date}"] * bool(date))
