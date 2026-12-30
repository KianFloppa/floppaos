#!/bin/sh
# Start of the lab's container: systemd needs cgroup v2, some PCs that run Docker still have v1. SPDX-License-Identifier: GPL-3.0-or-later
if [ "$(stat -fc %T /sys/fs/cgroup)" != cgroup2fs ]; then
  umount -R /sys/fs/cgroup 2>/dev/null
  mount -t cgroup2 none /sys/fs/cgroup && mkdir -p "/sys/fs/cgroup/$1" && echo $$ > "/sys/fs/cgroup/$1/cgroup.procs" && umount /sys/fs/cgroup || exit 1
  # a view of its own, in which that group is the top
  exec unshare -C sh -c 'mount -t cgroup2 none /sys/fs/cgroup && exec /usr/lib/systemd/systemd'
fi
exec /usr/lib/systemd/systemd
