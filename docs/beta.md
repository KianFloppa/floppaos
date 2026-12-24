# Beta channel

Prepared on 2026-12-24 and **not in use**. Nothing goes there unless Kian explicitly asks for it.

- **Versions:** normal releases are plain numbers (`0.1.8`). Only builds from the branch `beta` are called `0.2.0-beta.1` and so on.
- **Branch:** `beta`. Bring it up to date first: `git push origin main:beta`.
- **Publishing:** Actions → **packages** → Run workflow → branch `beta`. A push to the branch alone publishes nothing. The packages
  go to the release `packages-beta-x86_64`, signed with the same key. The normal channel `packages-x86_64` is never touched.
- **On a PC:** in `/etc/pacman.conf`, section `[floppaos]`, change `packages-x86_64` in the `Server` line to `packages-beta-x86_64`, then
  Update FloppaOS. Back: change the line again and run `sudo pacman -Syuu`.
- **Done with a test:** merge into `main` and give it a plain version number.
