# SPDX-License-Identifier: GPL-3.0-or-later
"""Leftovers on the Windows drive that can go, for "More space for FloppaOS" (used by the root helper "space").

Only fixed places are looked at: folders whose content Windows and its programs make again by themselves, the versions
before the last big update, the recycle bin and games Steam can download again. Links (Windows' junctions too) are never
followed, so nothing outside these places can be reached. Windows itself, programs, settings and own files are not in the list."""
import os
import re
import shutil
import stat
import time

WEEK = 7 * 86400
CHROMIUM = ("Google/Chrome", "Microsoft/Edge", "BraveSoftware/Brave-Browser", "Vivaldi")
# (id, name, explanation, ticked at first, only files older than this, the places: * is any folder; what is IN them goes)
PLACES = [
    ("temp", "Temporary files", "Older than a week. Programs forgot to delete them.", True, WEEK,
     ["Windows/Temp", "Users/*/AppData/Local/Temp"]),
    ("updates", "Downloaded updates", "Already installed. Windows downloads again what it still needs.", True, 0,
     ["Windows/SoftwareDistribution/Download", "Windows/SoftwareDistribution/DeliveryOptimization",
      "Windows/ServiceProfiles/NetworkService/AppData/Local/Microsoft/Windows/DeliveryOptimization/Cache"]),
    ("crashes", "Crash files", "Copies of the memory from crashes, for error reports.", True, 0,
     ["Windows/Minidump", "Windows/LiveKernelReports", "ProgramData/Microsoft/Windows/WER/ReportArchive",
      "ProgramData/Microsoft/Windows/WER/ReportQueue", "Users/*/AppData/Local/CrashDumps"]),
    ("shaders", "Graphics caches", "Games make them again, so their first start in Windows takes longer once.", True, 0,
     ["Users/*/AppData/Local/D3DSCache", "Users/*/AppData/Local/NVIDIA/DXCache", "Users/*/AppData/Local/NVIDIA/GLCache",
      "Users/*/AppData/LocalLow/NVIDIA/PerDriverVersion/DXCache", "Users/*/AppData/Local/AMD/DxCache",
      "Users/*/AppData/Local/AMD/DxcCache", "Users/*/AppData/Local/AMD/VkCache"]),
    ("browsers", "Browser caches", "Copies of websites. Passwords, bookmarks and logins stay.", True, 0,
     [f"Users/*/AppData/Local/{b}/User Data/*/{c}" for b in CHROMIUM for c in ("Cache", "Code Cache", "GPUCache")]
     + ["Users/*/AppData/Local/Mozilla/Firefox/Profiles/*/cache2"]),
    ("old", "Old Windows versions", "From before the last big update. After this you can't go back to that version.", False, 0,
     ["Windows.old", "$WINDOWS.~BT", "$Windows.~WS", "$GetCurrent"]),
    ("bin", "Recycle bin", "Everything in it, of every user. Gone for good.", False, 0, ["$Recycle.Bin/*"]),
]
FILES = {"crashes": ["Windows/MEMORY.DMP"]}


def real_dir(path):
    try:
        return stat.S_ISDIR(os.lstat(path).st_mode)
    except OSError:
        return False


def entries(path):
    try:
        with os.scandir(path) as it:
            return list(it)
    except OSError:
        return []


def find(root, place):
    """Real folders (or, as the last part, files) that a place stands for. Windows doesn't care about capital letters, Linux does."""
    at = [root]
    for part in place.split("/"):
        at = [e.path for d in at if real_dir(d) for e in entries(d)
              if not e.is_symlink() and (part == "*" and e.is_dir(follow_symlinks=False) or e.name.casefold() == part.casefold())]
    return at


def weigh(path):
    """Bytes on the disk of a file or folder, links not followed"""
    try:
        s = os.lstat(path)
    except OSError:
        return 0
    n = 0 if stat.S_ISLNK(s.st_mode) else s.st_blocks * 512
    if stat.S_ISDIR(s.st_mode):
        for e in entries(path):
            n += weigh(e.path)
    return n


def newest(path):
    """When something in it was last changed"""
    try:
        s = os.lstat(path)
    except OSError:
        return 0
    return max([s.st_mtime] + [newest(e.path) for e in entries(path)]) if stat.S_ISDIR(s.st_mode) else s.st_mtime


def things(root, ident):
    """What would be deleted for one line of the list"""
    now = time.time()
    for i, _, _, _, age, places in PLACES:
        if i == ident:
            for place in places:
                for d in find(root, place):
                    if real_dir(d):
                        for e in entries(d):
                            # the recycle bin's own small file stays, or Windows calls the bin damaged
                            if e.name.casefold() != "desktop.ini" and (not age or now - newest(e.path) > age):
                                yield e.path
            for place in FILES.get(i, []):
                yield from (f for f in find(root, place) if stat.S_ISREG(os.lstat(f).st_mode))


def inside(root, path):
    """The real folder for a path in Windows' own writing (C:\\Games\\Steam), only on this drive and without links"""
    m = re.fullmatch(r"[A-Za-z]:[\\/]+(.+)", path)
    parts = [p for p in re.split(r"[\\/]+", m[1]) if p] if m and path[0] in "Cc" else []
    if not parts or any(p in (".", "..", "*") for p in parts):
        return None
    found = find(root, "/".join(parts))
    return found[0] if found and real_dir(found[0]) else None


def games(root):
    """Steam's games on this drive: {id: (name, folder, manifest)}"""
    out, libraries = {}, []
    for steam in ("Program Files (x86)/Steam", "Program Files/Steam", "Steam", "SteamLibrary"):
        libraries += find(root, steam)
    for steam in list(libraries):
        for f in find(steam, "steamapps/libraryfolders.vdf") + find(steam, "config/libraryfolders.vdf"):
            try:
                text = open(f, encoding="utf-8", errors="replace").read(1 << 20)
            except OSError:
                continue
            libraries += [d for p in re.findall(r'"path"\s+"([^"]+)"', text) if (d := inside(root, p.replace("\\\\", "\\")))]
    for lib in dict.fromkeys(libraries):
        for apps in find(lib, "steamapps"):
            for e in entries(apps):
                m = re.fullmatch(r"appmanifest_(\d+)\.acf", e.name)
                if not m or not e.is_file(follow_symlinks=False):
                    continue
                text = open(e.path, encoding="utf-8", errors="replace").read(1 << 20)
                get = lambda k: (re.search(rf'"{k}"\s+"([^"]*)"', text) or ["", ""])[1]   # noqa: E731
                folder = get("installdir")
                # one plain folder name, nothing that leads somewhere else
                if m[1] == "228980" or not folder or re.search(r'[\\/*]', folder) or folder in (".", ".."):
                    continue
                for d in find(apps, "common/" + folder):
                    if real_dir(d):
                        out[m[1]] = (re.sub(r"[^\w .,:;!?&'+()\-]", "", get("name"))[:60] or folder, d, e.path)
    return out


def listing(root):
    """[{id, name, text, size, on}] with everything that is worth it, the largest first"""
    out = [{"id": i, "name": name, "text": text, "on": on, "size": sum(map(weigh, things(root, i)))} for i, name, text, on, _, _ in PLACES]
    out = [x for x in out if x["size"] >= 10 << 20]
    play = [{"id": "game-" + i, "name": name, "on": False, "size": weigh(d),
             "text": "Game. Steam in Windows can download it again. Saves inside the game's folder go too."} for i, (name, d, _) in games(root).items()]
    big = lambda l: sorted(l, key=lambda x: -x["size"])   # noqa: E731
    return big(out) + big([x for x in play if x["size"] >= 100 << 20])


def remove(root, path):
    """Deletes one thing. Still on this drive, and a link only as a link."""
    if os.path.commonpath([os.path.realpath(root), os.path.realpath(os.path.dirname(path))]) != os.path.realpath(root):
        return False
    try:
        if real_dir(path):
            shutil.rmtree(path)   # does not follow links and is safe against swapped folders
        else:
            os.unlink(path)
        return True
    except OSError as e:
        print(f"left: {path}: {e}", flush=True)
        return False


def clean(root, wanted, tell=lambda name, part: None):
    """Deletes the chosen lines; the bytes that became free"""
    s = os.statvfs(root)
    before, known, play = s.f_bfree * s.f_frsize, {p[0]: p[1] for p in PLACES}, games(root)
    for n, i in enumerate(wanted):
        if i in known:
            tell(known[i], n / len(wanted))
            for t in list(things(root, i)):
                remove(root, t)
        elif i.startswith("game-") and i[5:] in play:
            name, folder, manifest = play[i[5:]]
            tell(name, n / len(wanted))
            if remove(root, folder):
                remove(root, manifest)   # or Steam believes the game is still there
    os.sync()
    s = os.statvfs(root)
    return max(0, s.f_bfree * s.f_frsize - before)
