# Window manager (`packages/floppaos-wm`): not published
KDE's KWin 6.8.4 with four small patches (one is KDE's own fix), and `wm.rs`, which decides at every start whether ours or KDE's runs.

**Decision, 30 December 2026: KDE's KWin stays.** `wm-test.yml` measured both by turns, four times each, with a pretend full screen game that gives 240 pictures per second (no graphics card, so only the processor's part):

| KWin's main thread, ms per second (mean of 4) | KDE's | ours |
|---|---|---|
| game | 22.1 | 22.1 |
| game, 12 windows behind it | 23.5 | 23.6 |
| the same, mouse with 1000 messages per second | 48.1 | 46.3 |

The runs differ among themselves by more than that. For this every update of KDE would need a new build (over 20 minutes) of the program every game depends on.
All ways back to KDE's work (`tools/desktoplab/wm/start-test.sh`, 12 checks). The folder stays for the next idea; `tools/build-packages.sh` skips it.
