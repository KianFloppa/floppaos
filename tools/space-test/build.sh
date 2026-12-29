#!/bin/sh
# The programs of "More space" and "windows-folders" as the package builds them, into bin/ (not in git)
set -e; cd "$(dirname "$0")/../../packages/floppaos-setup"; mkdir -p ../../bin
for f in space windows-folders; do rustc --edition 2024 -D warnings -C opt-level=s -C lto=fat -C panic=abort -C strip=symbols -o "../../bin/$f" "$f.rs"; done
rustc --edition 2024 --test -o ../../bin/space-tests space.rs; ../../bin/space-tests
SPACE="$PWD/../../bin/space" python3 test-windows-clean.py
