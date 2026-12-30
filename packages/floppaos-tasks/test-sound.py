# SPDX-License-Identifier: GPL-3.0-or-later
"""Which window makes sound, with a real PipeWire that plays into nothing: python3 test-sound.py <the program "tasks">. Not as root.
Needs pipewire, pipewire-pulse, wireplumber, libpulse (pacat, pactl), and what test.py needs. It takes the pretend KWin of test.py."""
import os, re, subprocess, sys, time
from pathlib import Path
exec(compile(re.split(r"\nk = KWin\(\); k.windows", Path(__file__).with_name("test.py").read_text())[0], "test.py", "exec"))
(run / "pulse").mkdir(mode=0o700)
def pipewire():
    l = [subprocess.Popen([p], env=env, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL) for p in ["pipewire", "wireplumber", "pipewire-pulse"]]; all_.extend(l)
    for _ in range(100):
        if subprocess.run(["pactl", "info"], env=env, capture_output=True).returncode == 0: break
        time.sleep(0.1)
    subprocess.run(["pactl", "load-module", "module-null-sink", "sink_name=nothing"], env=env, check=True, stdout=subprocess.DEVNULL); return l
pw = pipewire()
# a program with a window, and its child plays: as in browsers
player = [sys.executable, "-c", "import subprocess, sys; p = subprocess.Popen(['pacat', '--raw', '/dev/zero']); print(p.pid, flush=True); sys.stdin.readline(); p.kill(); p.wait(); sys.stdin.readline()"]
def play(): p = subprocess.Popen(player, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); all_.append(p); child = int(p.stdout.readline()); all_.append(type("Child", (), {"poll": lambda s: None, "kill": lambda s: subprocess.run(["kill", "-9", str(child)], stderr=subprocess.DEVNULL)})()); return p
p = play(); k = KWin(); k.windows = {"w1": dict(app="firefox", pid=p.pid), "w2": dict(app="mail", pid=os.getpid())}; c = Core(); c.tell("set", {"pins": []})
def state(s): x, y = a(s, "firefox.desktop")["windows"][0], a(s, "mail.desktop")["windows"][0]; return (x["sound"], x["muted"], y["sound"])
def inputs(): return subprocess.run(["pactl", "list", "sink-inputs"], env={**env, "LANG": "C"}, capture_output=True, text=True).stdout
c.until(lambda s: state(s) == (True, False, False), "sound"); ok("the window whose child plays, and not the one above it")
c.tell("mute", "w1", True); c.until(lambda s: state(s)[1], "muted"); assert "Mute: yes" in inputs(); c.tell("mute", "w1", False); c.until(lambda s: not state(s)[1], "not muted"); ok("mute and back")
for _ in range(50):       # a stream that is new says 0 % for a moment
    if "100%" in inputs(): break
    time.sleep(0.1)
time.sleep(0.5)
for _ in range(4): c.tell("volume", "w1", -5)
for _ in range(20):
    if " 80%" in inputs(): break
    time.sleep(0.1)
assert " 80%" in inputs(), re.findall("Volume.*", inputs()); c.until(lambda s: a(s, "firefox.desktop")["windows"][0]["volume"] == 80 and "volume" not in a(s, "mail.desktop")["windows"][0], "80"); ok("four steps of the wheel are 20 percent")
for x in pw: x.terminate(); x.wait()
c.until(lambda s: not state(s)[0], "silence"); pw = pipewire(); p2 = play(); k.shut("w1"); k.open("w1", app="firefox", pid=p2.pid); c.until(lambda s: state(s)[0], "sound again", 10); ok("PipeWire starts again")
p2.stdin.write("\n"); p2.stdin.flush(); c.until(lambda s: not state(s)[0], "the end of the sound"); ok("the sound ends"); print("everything as it should be")
