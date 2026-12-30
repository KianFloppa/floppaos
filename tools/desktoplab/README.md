# Floppa Desktop's lab
A real Plasma without a screen: systemd, KWin that draws into memory, plasmashell as KDE's own service, pictures with spectacle. Needs Docker and an image with Plasma (`IMAGE`, "fdlab").

| File | What it does |
|---|---|
| `lab.sh OUT PACKAGE ...` | builds packages (`floppaos-tray=/its/worktree`; `~tray` is a stand-in), changes a KDE layout over, breaks every part on purpose, goes back. `QUICK=1`: without numbers. `KEEP=1`: the container stays. `DOCKER_MORE="--network host"`: behind a proxy |
| `test.sh`, `old-layout.js`, `pretend.sh` | the test itself, the layout of a user of KDE's parts, the stand-ins |
| `boot.sh`, `session.sh`, `in.sh` | systemd in a container (also with cgroup v1), the session, a command inside it |
| `udmabuf.c` | KWin 6.8 needs `/dev/udmabuf` to draw without a graphics card: shared memory stands in for it |
| `wm/start-test.sh` | which window manager starts: ours, or KDE's when something is wrong |
| `wm/measure.sh`, `wm/game.c`, `wm/mouse.c`, `wm/hot.py` | a pretend full screen game (its pictures as memory of the graphics card), a mouse with 1000 messages per second, windows behind it; what KWin needs of the processor, and where |
