#!/bin/bash
# small/build.sh [all]: builds the bar and its panels (all: every core and its QML too) into this system. In the lab's container as root, the repo at /repo, /t for what is built. SPDX-License-Identifier: GPL-3.0-or-later
cd /repo/packages; export CARGO_TARGET_DIR=/t/cargo; bad=0
b(){ cargo build -q --release --locked --manifest-path $1/core/Cargo.toml || { echo "FAIL $1"; bad=1; }; }
if [ "$1" = all ]; then
 for n in tasks tray network sound bluetooth power drives player clipboard notifications; do b floppaos-$n; install -Dm755 /t/cargo/release/$n /usr/lib/floppaos/$n || ls /t/cargo/release; done
 for n in network sound bluetooth power drives player clipboard notifications clock; do [ $n = clock ] && { b floppaos-clock; C=-DCORE=/t/cargo/release/$(ls /t/cargo/release | grep '^lib.*clock.*\.a$' | head -1); } || C=; cmake $C -S floppaos-$n/ui -B /t/ui-$n -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr >/t/$n.log 2>&1 && cmake --build /t/ui-$n >>/t/$n.log 2>&1 && cmake --install /t/ui-$n >>/t/$n.log || { echo "FAIL ui $n"; tail -8 /t/$n.log; bad=1; }; done
fi
b floppaos-shell; install -Dm755 /t/cargo/release/shell /usr/lib/floppaos/shell; mkdir -p /usr/lib/floppaos/relay; for n in network sound bluetooth power drives player clipboard; do ln -sf ../shell /usr/lib/floppaos/relay/$n; done
cmake -S floppaos-shell/panels -B /t/panels -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr >/t/panels.log 2>&1 && cmake --build /t/panels >>/t/panels.log 2>&1 && cmake --install /t/panels >>/t/panels.log || { echo FAIL panels; grep -E 'error|Error' -A4 /t/panels.log | head -40; bad=1; }
echo done $bad
