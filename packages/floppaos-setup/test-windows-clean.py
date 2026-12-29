#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Test of windows_clean.rs on a folder (or, given as the first argument, a mounted empty NTFS drive): leftovers go, and nothing
else does: own files, saves, programs, whatever a link points to."""
import json, os, subprocess, sys, tempfile, time
from pathlib import Path
SPACE = os.environ.get("SPACE")
if not SPACE:
    SPACE = tempfile.mkdtemp() + "/space"; subprocess.run(["rustc", "--edition", "2024", "-o", SPACE, Path(__file__).parent / "space.rs"], check=True)
def ask(*a): return json.loads(subprocess.run([SPACE, "--clean-test", *a], capture_output=True, text=True, check=True).stdout)
class c: listing = staticmethod(lambda at: ask(at)); clean = staticmethod(lambda at, what: ask(at, *what))
R, MB = Path(sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp()), 1 << 20
out = Path(tempfile.mkdtemp()); (out / "mine").mkdir(); (out / "mine/a").write_bytes(b"x")
old = time.time() - 30 * 86400
def put(p, mb=12, when=old):
    f = R / p; f.parent.mkdir(parents=True, exist_ok=True); f.write_bytes(os.urandom(MB) * mb); os.utime(f, (when, when)); os.utime(f.parent, (when, when)); return f
gone = [put("Windows/TEMP/a.tmp"), put("Windows/Temp2/../Temp3/x") and put("Users/Kian/AppData/Local/Temp/dir/b.tmp"), put("Windows/SoftwareDistribution/Download/kb/u.cab"), put("Windows/MEMORY.DMP"), put("Users/Kian/AppData/Local/CrashDumps/g.dmp"),
        put("Users/Kian/AppData/Local/D3DSCache/1/x.bin"), put("Users/Kian/AppData/Local/Google/Chrome/User Data/Default/Cache/f"), put("Windows.old/Windows/x.dll"), put("$Recycle.Bin/S-1-5-21-1/$RABC.mp4"),
        put("Games/SteamLibrary/steamapps/common/Big Game/data.pak", 110), R / "Games/SteamLibrary/steamapps/appmanifest_10.acf"]
stay = [put("Windows/System32/kernel32.dll"), put("Windows/Temp3/x"), put("Windows/Temp/new.tmp", 1, time.time()), put("Users/Kian/Documents/thesis.docx"), put("Users/Kian/AppData/Local/Google/Chrome/User Data/Default/Login Data"),
        put("Users/Kian/AppData/Local/Game/Saved/save.sav"), put("$Recycle.Bin/S-1-5-21-1/desktop.ini", 1), put("Program Files (x86)/Steam/steam.exe"), put("Program Files (x86)/Steam/steamapps/common/Other/game.exe", 110), put("Program Files/App/app.exe"), put("Users/Kian/Videos/v.mp4")]
os.symlink(out / "mine", R / "Users/Kian/AppData/Local/Temp/link"); os.symlink(out / "mine", R / "Users/All Users"); os.symlink("/", R / "Windows/SoftwareDistribution/Download/root"); (R / "Windows/Minidump").symlink_to(out / "mine")
A = R / "Program Files (x86)/Steam/steamapps"
(A / "libraryfolders.vdf").write_text('"libraryfolders"\n{\n"0"\n{\n"path"\t\t"C:\\\\Program Files (x86)\\\\Steam"\n}\n"1"\n{\n"path"\t\t"C:\\\\games\\\\SteamLibrary"\n}\n"2"\n{\n"path"\t\t"D:\\\\x"\n}\n"3"\n{\n"path"\t\t"C:\\\\..\\\\..\\\\etc"\n}\n}\n')
(A / "appmanifest_20.acf").write_text('"AppState"\n{\n"appid" "20"\n"name" "Other <b>One</b>"\n"installdir" "Other"\n}\n'); (A / "appmanifest_30.acf").write_text('"name" "Evil"\n"installdir" "..\\\\..\\\\..\\\\Users"\n'); (A / "appmanifest_31.acf").write_text('"name" "Evil"\n"installdir" ".."\n')
gone[-1].write_text('"name" "Big Game"\n"installdir" "big game"\n')
L = c.listing(str(R)); ids = [x["id"] for x in L]; print([(x["id"], x["size"] >> 20, x["on"]) for x in L])
assert set(ids) == {"temp", "updates", "crashes", "shaders", "browsers", "old", "bin", "game-10", "game-20"}, ids
assert {x["id"] for x in L if x["on"]} == {"temp", "updates", "crashes", "shaders", "browsers"} and all(x["name"].count("<") == 0 for x in L)
assert c.clean(str(R), ["game-99", "nothing", "game-30"]) < MB and all(f.exists() for f in gone + stay)
free = c.clean(str(R), [i for i in ids if i != "game-20"]); print("free:", free >> 20, "MB")
assert not [f for f in gone if f.exists()], [f for f in gone if f.exists()]
assert not [f for f in stay if not f.exists()], [f for f in stay if not f.exists()]
assert (out / "mine/a").exists() and (R / "Users/All Users").is_symlink() and (R / "Windows/Minidump").is_symlink() and not (R / "Windows/SoftwareDistribution/Download/root").is_symlink()
assert [x["id"] for x in c.listing(str(R))] == ["game-20"]; print("ok leftovers are gone, everything else is there")
