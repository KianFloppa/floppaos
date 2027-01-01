# AMD's Vulkan driver, built faster (`packages/floppaos-radv`), 1 January 2027

**Paused since 0.7.14.** It works, and it is faster at its own work, but that is a small part of a picture, and every new Mesa needs a build and a check of 25 minutes. Where the graphics card is the
limit nobody can feel it, and Kian did not. The package stays in the repository, is not built (`tools/build-packages.sh`) and not offered; PCs that had it lose it with the update (`install-default-apps`).
Worth another look when it can be measured in a game on a real card, or for games where the processor is the limit. Public page: `site/driver/`.

Mesa's RADV in exactly Arch's version, same source. Two things are different: it is built for processors with AVX2 (x86-64-v3), and with a profile (PGO):
it is built once with counters, `vkoverhead` asks it for everything it can do, and the compiler then knows what is asked for most. No LTO: Mesa refuses it
because it caused bugs that nobody can find.

## Measured (`tools/radvlab`, GitHub's PC, no graphics card: Mesa's pretend one), orders per second against Arch's file
| Round | Build | Drawing (tests 0 to 6) | All measured tests |
|---|---|---|---|
| 1, most measured tests not in the training | Clang, only for newer processors | slower | -3.9 % (26 tests) |
| 1 | Clang with profile | slower, up to 16 % | +25.3 % |
| 2, drawing in the training, most others not | Arch's own a second time | -0.1 % | -0.1 % (29 tests) |
| 2 | GCC, only for newer processors | +5.1 % | +1.4 % |
| 2 | GCC with profile | +24.3 % | +12.5 % |
| 2 | Clang with profile | +13.8 % | +21.5 % |
| 3, everything in the training, on an AMD EPYC 9V74 (Zen 4, like a Ryzen 7000) | Arch's own a second time | 0 % | -0.6 % (28 tests) |
| 3 | **GCC with profile: this one is the package** | **+11.2 %** (-1 to +16.5) | **+12.0 %**, worst test -4.6 % |
| 3 | Clang with profile | -1.0 % | +21.5 % |

In round 2 single tests were slower, down to -24 %: what is not in the training counts as unimportant. So the package trains with everything.

**This is no number of FPS.** It is the driver's share of the processor's work, a small part of what a game does, and where the card is the limit (THE FINALS
on Kian's PC: 93 % busy) the average hardly moves. No real card and no game has run with it yet.

## How it gets to the game
- The file is in `/usr/lib/floppaos/radv`, `choose` puts a link into `/usr/lib/glibc-hwcaps/x86-64-v3`, where only processors with AVX2 look. Arch's file is never touched.
- Steam's containers (steamrt3 and steamrt4) take it from there: `tools/radvlab/box.sh`, workflow `radvbox`.
- `choose` runs after each update of `vulkan-radeon` or ours. Another version or build of Arch's: the link goes, Arch's driver is used until ours is there for it
  (the daily packages run builds it).
- `make.sh` measures at the end. Not at least 4 % faster, a single test 15 % slower, or one that fails: no package (happened with Clang on 1 January: drawing -1.7 %).
- 32-bit games keep Arch's driver. Mesa keeps finished shaders for each build of the driver, so the first start of a game makes them once more.
- To be added in System Settings, Apps ("trial"). By default only after real PCs ran it for a while.
