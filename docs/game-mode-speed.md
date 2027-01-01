# What runs next to a game, and what it costs

Looked at on 30 December 2026. All numbers are from a virtual PC (2 cores of a Xeon, 2.1 GHz, Linux 6.18) with pretend programs: 300 small
processes, a game with 700 open files and a wineserver with 900, Steam, Discord, a streaming app and a browser with 25 processes.
**They are not from a real game or the real PC, and no FPS were measured on one.**

## Our own programs during a game

Processor time in thousandths of a second per second (10 = 1 % of one core), averages of two runs.

| Program | Before | After | What changed |
| --- | --- | --- | --- |
| `gamenet` (network part of Game Mode) | 7.0 | 1.9 | A game's open files are only gone through when there is a new connection. Known processes are read every fourth time, TCP and `tc` every second time. Its longest piece of work, every 2 s: 11 to 15 ms before, 2.3 ms now (sometimes still 13 to 16) |
| `gamemode daemon` | 0.56 | 0.18 | Apps that are already sorted into "waits" or "live" are not looked at again |
| `app-limits watch`, Floppa Browser | 0.35 | 0.13 | Asks every 2 s instead of 0.7 s when no tab was opened for half a minute; does not read each tab's group |
| `usage serve` (living desktop, only while it can be seen and wants it) | 2.65 | 2.0 | Only reads the disk use of processes that did something. The game's files only when it has a new connection (that part could not be measured here: no BPF) |
| `fans daemon` (only with an own curve) | not measured | not measured | Asks the mainboard's chip every 6 s instead of 2 s. Linux's driver reads the whole chip for any question when its last answer is older than 1.5 s (`nct6775-core.c`) |

Together about 1 % of one core before and under half of that now. On six cores with twelve threads that is **too little to see in the FPS**. It is
less work that can fall into the middle of a picture, no more than that.

## Where a rewrite in Rust brings nothing for FPS

Python and shell that is left does not run during a game: `floppaos-mouse` (once at the login and when its page is open), `floppaos-pc-check`,
`nvidia-driver`, `install-*`, `update-system`, `restart-*`, the hooks of pacman. The cores of the network panel and the sound panel are Rust and sleep until
something happens (the sound one wakes 25 times a second while it shows the microphone's level). The living desktop stops when a
window covers it.

## Services of the system get a tenth of the share (new)

`system.slice` stands next to everything the user started, with the same share. Up to now a busy service (a crash being packed, PackageKit, a container)
could take half of the processor from a game. During a game its `cpu.weight` is 10 instead of 100, afterwards 100 again. Pretend game
of `tools/cpulab` next to a pretend service that wants every core, 5 runs of 12 s each (cgroup v1 shares, the same rule of the scheduler):

| Share of the services | FPS | 1 % low |
| --- | --- | --- |
| same as the game (before) | 130 | 68 |
| a third | 165 | 88 |
| **a tenth (now)** | **187** | **96** |
| only what is left (`cpu.idle`) | 207 | 101 |

Not `cpu.idle`: NetworkManager and Bluetooth are in there. When no service is busy this changes nothing.

## Tried and left out

- `vm.page-cluster=0` for packed memory (zram), recommended in many places (Pop!_OS 2022, CachyOS): one page took 5.9 to 6.2 us with it and 5.3 to
  6.3 us without. Linux skips reading ahead for zram by itself (`SWP_SYNCHRONOUS_IO` in `mm/memory.c`), so it does nothing.
- Direct scanout and tearing in full screen: KWin has both. Plasma 6.8 widened the first for Intel and NVIDIA
  (phoronix.com/news/Plasma-6.8-Full-Screen-Perf, 29 August 2026). Nothing to add.
- Another scheduler (sched_ext): Linux 7.3 got a rebuilt one for control groups, which is what Game Mode uses
  (phoronix.com/news/Linux-7.3-Scheduler, 19 August 2026: better lowest FPS, on an old Sandy Bridge). First see what that does.

## 1 January 2027: what a real match on Kian's PC showed

`last-game`, 24 minutes of THE FINALS (RX 9060 XT, Ryzen 5 7500F, overclock level from his own choice): card 93 % busy, 3282 MHz, 168 W, hottest spot 94 degrees; processor 89 degrees on average.
So the card is the limit there. What frees the processor brings smoother lows at most; what other programs take from the card is missing in the FPS. Since 0.7.8 `last-game` has that
as `others` ([[name, percent]]): read it there instead of asking for a test, he wants none. He also wants nobody to change or research his overclock.

Linux has no way yet to give programs a share of the card (`drm.weight`): it is still a proposal on the kernel's list. Look again with each new kernel.

Arch's kernel 7.3.11, read from its config: full preemption, 1000 Hz, sched_ext, cache aware scheduling, big pages always. Nothing to change there. `zswap` was on in front of zram: off since 0.7.8.

## Not done, needs a yes and a test on the real PC

- `memory.low` for the game's group: other apps are packed away before the game. The kernel only does it as well as it can and gives it up in need
  (docs.kernel.org/admin-guide/cgroup-v2.html). Not measurable here (cgroup v1).
- `cpuset.cpus`: other apps, not voice and stream, only on two of the six cores. No measurement for a processor like the 7500F found.
- `/dev/cpu_dma_latency` held open during a game: cores don't fall into deep sleep. Can cost FPS, because one core is fastest while others sleep.
- `PROTON_ENABLE_WAYLAND=1`: no FPS numbers found. Steam's overlay fails with it in Proton-CachyOS, works in GE-Proton
  (discuss.cachyos.org/t/37823, October and November 2026).

## Measuring in a real game: gone since 0.7.14

`floppaos-fps-test` (0.6.70) and its button on the page Game Mode (0.7.5) switched `cpuset.cpus` and `/dev/cpu_dma_latency` on and off while somebody played. In a real match the scene changes more than
these two can change, so the answer was chance, and for ten minutes the game ran with things that may be worse. Kian wants no tests and no buttons for them: what is not known to help stays out.
### How it was done (for the record)

`cpuset.cpus` and `/dev/cpu_dma_latency` (at most 50 us, not 0) can now be compared in a real game: `packages/floppaos-setup/fps-test.rs`, result in `/var/log/floppaos-fps-test`.
Only what is BETTER there goes into Game Mode. `memory.low` and Proton's Wayland can't be switched while a game runs.

Streaming, read in the source on 30 December 2026 (Floppa Studio 0.8.9, OBS 33.0.3, Aitum 1.2.6): nothing to gain in the code. The four outputs use the encoders that take the picture straight from the
card (`*_vaapi_tex`), smaller sizes are scaled on the card, the scene is drawn once and used again (`can_reuse_mix_texture`). What is left is the number of encodes itself.

Since 0.7.5 the page Game Mode has a button for it (`floppaos-fps-test.service`, `--auto`): what is BETTER goes into `/etc/floppaos/gamemode-extra`, and `gamemode.rs` (`Extra`) switches it on in every game. Nobody has run it in a real game yet.
