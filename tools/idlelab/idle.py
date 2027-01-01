#!/usr/bin/env python3
"""What keeps the processor busy when nobody does anything? Both systems of tools/compare, each with the seconds in the taskbar's clock on and off.

idle.py <folder> [rounds]   root, /dev/kvm; <folder>/arch and <folder>/floppaos, installed and with the helper (tools/compare/prepare.sh)
If the seconds are the reason, FloppaOS calms down without them and Arch gets busier with them.
SPDX-License-Identifier: GPL-3.0-or-later
"""
import collections
import json
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'compare'))
import compare  # noqa: E402

CLOCKS = ('org.floppaos.clock', 'org.kde.plasma.digitalclock')
# who wakes whom and which timers run out, 20 seconds
TRACE = r'''cd /sys/kernel/tracing || exit; echo 8192 > buffer_size_kb; echo > trace; echo 1 > events/sched/sched_waking/enable; echo 1 > events/timer/hrtimer_expire_entry/enable
echo 1 > tracing_on; sleep 20; echo 0 > tracing_on; echo 0 > events/enable
echo "#waking"; grep sched_waking: trace | sed -E 's/^ *(.*)-[0-9]+ +\[.*sched_waking: comm=(.*) pid=.*/\1 -> \2/' | sort | uniq -c | sort -rn | head -45
echo "#timers"; grep hrtimer_expire trace | grep -o 'function=[^ ]*' | sort | uniq -c | sort -rn | head -12'''


def seconds(folder, part, on):
    """Writes the setting into the file of the taskbar while the system is off. Returns what was there."""
    with tempfile.TemporaryDirectory() as m:
        loop = subprocess.run(['losetup', '-Pf', '--show', f'{folder}/disk.raw'], check=True, capture_output=True, text=True).stdout.strip()
        try:
            subprocess.run(['mount', f'{loop}p{part}', m], check=True)
            file = Path(m, 'home/tester/.config/plasma-org.kde.plasma.desktop-appletsrc')
            groups = re.split(r'(?m)^(?=\[)', file.read_text())
            # only clocks in the taskbar's order: an old one may still be in the file
            clock = next(g for name in CLOCKS for g in groups if re.search(rf'^plugin={re.escape(name)}$', g, re.M)).split('\n', 1)[0]
            want, was = clock + '[Configuration][Appearance]', None
            for i, g in enumerate(groups):
                if g.split('\n', 1)[0] == want:
                    was = re.search(r'^showSeconds=(.*)$', g, re.M)
                    groups[i] = re.sub(r'(?m)^showSeconds=.*\n', '', g).replace(want + '\n', f'{want}\nshowSeconds={"Always" if on else "Never"}\n', 1)
                    break
            else:
                groups.append(f'\n{want}\nshowSeconds={"Always" if on else "Never"}\n')
            file.write_text(''.join(groups))   # written in place: owner and rights stay
            return was and was[1]
        finally:
            subprocess.run(['umount', m], check=False)
            subprocess.run(['losetup', '-d', loop], check=True)


def threads(text):
    """Times per second that each thread woke up by itself, by program and name of the thread."""
    a, _, b = text.split('#whole\n')
    found = []
    for part in (a, '/proc/' + b.split('/proc/', 1)[1]):
        names, count = {}, {}
        for pid, task, key, value in re.findall(r'^/proc/(\d+)/task/(\d+)/status:(\w+):\s+(.*)$', part, re.M):
            if key == 'Name':
                names[pid, task] = value
            elif key == 'voluntary_ctxt_switches':
                count[pid, task] = int(value)
        found.append((names, count))
    (_, before), (names, after) = found
    sums = collections.Counter()
    for (pid, task), n in after.items():
        if (pid, task) in before:
            sums[f'{names.get((pid, pid), "?")} / {names[pid, task]}'] += (n - before[pid, task]) / 60
    return {k: round(v, 2) for k, v in sums.most_common(30) if v > .05}


def main(folder, rounds):
    shots = folder / 'shots'
    shots.mkdir(exist_ok=True)
    kinds = [('floppaos', True), ('floppaos', False), ('arch', False), ('arch', True)]
    got = {k: [] for k in kinds}
    for name in compare.SYSTEMS:
        compare.prepare(folder / name, shots, name)
    for n in range(rounds):
        for kind in kinds:
            name, on = kind
            was = seconds(folder / name, 5 if name == 'floppaos' else 2, on)
            pc, _, begin = compare.boot(folder / name, None, name)
            time.sleep(max(0, begin + 150 - pc.now()))
            used = pc.cpu()
            text = pc.ask('idle', 180)
            one = compare.idle(text, pc.cpu() - used)
            one['threads'] = threads(text)
            if n == 0:
                pc.shot(shots / f'{name}-seconds-{"on" if on else "off"}.png')
            if n == rounds - 1:
                one['trace'] = pc.ask(TRACE, 90)
            pc.off()
            got[kind].append(one)
            compare.say(f'{n + 1} {name}, seconds {"on" if on else "off"} (before: {was}): {one["idle_cpu_s"]:.2f} s, outside {one["idle_cpu_outside_s"]:.2f} s, {one["interrupts_per_s"]:.0f} interrupts, {one["switches_per_s"]:.0f} switches')
    (folder / 'idle.json').write_text(json.dumps({f'{s}, seconds {"on" if o else "off"}': v for (s, o), v in got.items()}, indent=1))
    print('\n| | ' + ' | '.join(f'{s}, seconds {"on" if o else "off"}' for s, o in kinds) + ' |\n|---' + '|---:' * len(kinds) + '|')
    for key, digits in (('idle_cpu_s', 2), ('idle_cpu_outside_s', 2), ('interrupts_per_s', 0), ('switches_per_s', 0)):
        print(f'| {key} | ' + ' | '.join(f'{statistics.median(v):.{digits}f} ({min(v):.{digits}f} to {max(v):.{digits}f})' for v in ([x[key] for x in got[k]] for k in kinds)) + ' |')
    for (s, o), starts in got.items():
        last = starts[-1]
        print(f'\n== {s}, seconds {"on" if o else "off"}\nprocessor: {last["who_cpu"]}\nthreads, wake-ups per second: {last["threads"]}\n{last["trace"]}')


if __name__ == '__main__':
    main(Path(sys.argv[1]).resolve(), int(sys.argv[2]) if len(sys.argv) > 2 else 3)
