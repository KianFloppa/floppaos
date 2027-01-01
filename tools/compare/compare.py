#!/usr/bin/env python3
"""Measures two installed systems in the same virtual PC, by turns (README.md says what and why).

compare.py run <folder> [starts]   needs root, /dev/kvm and <folder>/arch and <folder>/floppaos with disk.raw and vars.fd
compare.py table <result.json>...  the readable table, several runs next to each other
SPDX-License-Identifier: GPL-3.0-or-later
"""
import base64
import collections
import json
import os
import re
import socket
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
SYSTEMS = {
    'arch': {'name': 'Arch with KDE', 'update': 'pacman -Syu --noconfirm', 'files': 'dolphin', 'settings': 'systemsettings', 'terminal': 'konsole'},
    # as the button "Update FloppaOS" does it. After that the boot menu as the installer makes it when FloppaOS is alone on the PC
    'floppaos': {'name': 'FloppaOS', 'zone': 'Europe/Berlin',   # install-test.sh puts it next to Windows, so its clock has local time
                 'update': '/usr/lib/floppaos/update-system; c=$?; tail -n 25 /run/floppaos-update.log; ' + """
        sed -i -e '/^GRUB_THEME=/d' /etc/default/grub; grub-mkconfig -o /boot/grub/grub.cfg 2>&1 | tail -n 4
        cat > /run/quiet.sh <<'QUIET'\n""" + (HERE / '../../installer/grub-quiet.sh').read_text() + "\nQUIET\nsh /run/quiet.sh; (exit $c)",
                 'files': 'floppa-files', 'settings': 'systemsettings', 'terminal': 'floppa-terminal'},
}
APPS = ('files', 'settings', 'terminal')
PASSWORD = 'testtest1'
TICK = os.sysconf('SC_CLK_TCK')


def say(*words):
    print(time.strftime('%H:%M:%S'), *words, flush=True)


class Pc:
    """One start of the virtual PC. Everything about it is the same for both systems, only the drive is another one."""

    def __init__(self, folder, zone='UTC'):
        self.folder = folder
        for name in ('qmp', 'agent'):
            Path(f'/dev/shm/{name}').unlink(missing_ok=True)
        # the drive is read for real at every start, not from the memory of the runner
        subprocess.run('sync; echo 3 > /proc/sys/vm/drop_caches', shell=True, check=True)
        self.born = time.monotonic()
        self.qemu = subprocess.Popen([
            'qemu-system-x86_64', '-machine', 'q35', '-accel', 'kvm', '-cpu', 'host', '-smp', '4', '-m', '8192',
            '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', f'if=pflash,format=raw,file={folder}/vars.fd',
            '-drive', f'file={folder}/disk.raw,format=raw,if=none,id=d,cache=writeback,discard=unmap', '-device', 'nvme,drive=d,serial=floppa',
            '-serial', 'none', '-vga', 'std', '-device', 'qemu-xhci', '-device', 'usb-tablet', '-display', 'none', '-rtc', 'base=localtime', '-nic', 'user,model=virtio-net-pci',
            '-device', 'virtio-serial-pci', '-chardev', 'socket,path=/dev/shm/agent,server=on,wait=off,id=a', '-device', 'virtserialport,chardev=a,name=compare.0',
            '-qmp', 'unix:/dev/shm/qmp,server=on,wait=off'], env={**os.environ, 'TZ': zone})
        self.qmp = self.connect('qmp').makefile('rw')
        self.qmp.readline()
        self.cmd('qmp_capabilities')
        self.agent = self.connect('agent')
        self.text, self.kernel = b'', None

    def connect(self, name):
        for _ in range(200):
            link = socket.socket(socket.AF_UNIX)
            try:
                link.connect(f'/dev/shm/{name}')
                return link
            except OSError:
                link.close()
                time.sleep(.02)
        raise SystemExit('QEMU did not start')

    def now(self):
        return time.monotonic() - self.born

    def cmd(self, what, **with_):
        self.qmp.write(json.dumps({'execute': what, 'arguments': with_}) + '\n')
        self.qmp.flush()
        while True:
            answer = json.loads(self.qmp.readline())
            if 'return' in answer or 'error' in answer:
                return answer

    def key(self, *keys):
        self.cmd('send-key', keys=[{'type': 'qcode', 'data': k} for k in keys])
        time.sleep(.15)

    def nudge(self):
        for x in (600, 640):
            self.cmd('input-send-event', events=[{'type': 'abs', 'data': {'axis': 'x', 'value': x * 32767 // 1280}}, {'type': 'abs', 'data': {'axis': 'y', 'value': 300 * 32767 // 800}}])
            time.sleep(.2)

    def frame(self):
        """The picture on the screen, every fourth point of every fourth line: enough to compare, and quick."""
        import numpy
        at = self.now()
        self.cmd('screendump', filename='/dev/shm/frame.ppm')
        raw = Path('/dev/shm/frame.ppm').read_bytes()
        head = re.match(rb'P6\s+(\d+)\s+(\d+)\s+255\s', raw)
        w, h = int(head[1]), int(head[2])
        return at, numpy.frombuffer(raw, numpy.uint8, w * h * 3, head.end()).reshape(h, w, 3)[::4, ::4].astype(numpy.int16)

    def shot(self, to):
        self.cmd('screendump', filename='/dev/shm/shot.ppm')
        subprocess.run(['convert', '/dev/shm/shot.ppm', str(to)], check=False)

    def cpu(self):
        """Seconds of processor time the whole virtual PC used so far, seen from outside."""
        f = Path(f'/proc/{self.qemu.pid}/stat').read_text().rsplit(') ', 1)[1].split()
        return (int(f[11]) + int(f[12])) / TICK

    def line(self, seconds):
        self.agent.settimeout(max(seconds, .01))
        while b'\n' not in self.text:
            try:
                more = self.agent.recv(1 << 16)
            except (TimeoutError, BlockingIOError):
                return None
            if not more:
                raise RuntimeError('the virtual PC is gone')
            self.text += more
        line, self.text = self.text.split(b'\n', 1)
        return line.decode()

    def hello(self, seconds=.001):
        """Has the helper said its first word? From then on it answers."""
        while not self.kernel and (line := self.line(seconds)):
            self.kernel = line.startswith('hello ')
        return self.kernel

    def ask(self, what, seconds=120):
        text = (HERE / 'inside.sh').read_text() + '\n' + what + '\n'
        self.agent.sendall(base64.b64encode(text.encode()) + b'\n')
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            line = self.line(end - time.monotonic())
            if line and line.startswith('='):
                return base64.b64decode(line[1:]).decode(errors='replace')
        raise RuntimeError(f'no answer to: {what[:60]}')

    def watch(self, quiet, limit, step, ready=lambda: True):
        """Pictures until nothing has moved for a while. Small things (a cursor, the clock) don't count as moving."""
        frames, moved, load, again = [self.frame()], self.now(), [(self.now(), self.cpu())], 0
        while self.now() - frames[0][0] < limit:
            time.sleep(step)
            new = self.frame()
            self.hello()
            if differs(frames[-1][1], new[1]) > .003:
                moved = new[0]
            # a picture that did not change is the same object, so a long wait takes no memory
            frames.append((new[0], frames[-1][1]) if differs(frames[-1][1], new[1]) == 0 else new)
            load.append((self.now(), self.cpu()))
            if self.now() - moved > quiet and self.now() > again:
                if ready():
                    return frames, moved, load
                again = self.now() + 3
        raise RuntimeError('the screen never came to rest')

    def off(self):
        try:
            self.agent.sendall(base64.b64encode(b'systemctl poweroff') + b'\n')
            self.qemu.wait(90)
        except (subprocess.TimeoutExpired, OSError):
            say('it did not switch off by itself')
            self.qemu.kill()
            self.qemu.wait()

    def kill(self):
        self.qemu.kill()
        self.qemu.wait()


def differs(a, b):
    """How much of two pictures differs, 0 to 1."""
    return 1.0 if a.shape != b.shape else float((abs(a - b).max(axis=2) > 16).mean())


def finished(frames, rest, before=None, bar=False, after=0, proof=None):
    """When everything that one can see was there for the first time. Counted are only points with detail (edges, icons, text): on a black
    desktop an empty black screen is nearly the same picture, and would look finished long before the icons come.
    rest: the last seconds, in which only things that always move (a clock with seconds) still changed; those points don't count.
    before: the picture before, for programs: only what they changed counts. bar: the taskbar must be there on its own as well."""
    import numpy
    end = frames[-1][1]
    same = lambda a, b: abs(a - b).max(axis=2) <= 16
    mask = numpy.zeros(end.shape[:2], bool)
    mask[:, :-1] |= ~same(end[:, :-1], end[:, 1:])
    mask[:-1] |= ~same(end[:-1], end[1:])
    for at, picture in frames:
        if at > frames[-1][0] - rest and picture is not end:
            mask &= same(picture, end)
    if before is not None:
        mask &= ~same(before, end)
    parts = [(slice(None), mask)] + ([(slice(-11, None), mask[-11:])] if bar else [])
    if any(m.sum() < 40 for _, m in parts):
        raise RuntimeError('too little on the screen to see when it is finished')
    for n, (at, picture) in enumerate(frames):
        if at >= after and picture.shape == end.shape and differs(picture, end) <= .05 and all(same(picture[rows], end[rows])[m].mean() >= .9 for rows, m in parts):
            if proof:   # the picture that counted, and the one before it
                for name, one in (('before', frames[max(n - 1, 0)][1]), ('finished', picture)):
                    Path('/dev/shm/proof.ppm').write_bytes(b'P6 %d %d 255\n' % (one.shape[1], one.shape[0]) + one.astype(numpy.uint8).tobytes())
                    subprocess.run(['convert', '/dev/shm/proof.ppm', f'{proof}-{name}.png'], check=False)
            return at
    raise RuntimeError('never finished')


def calm(load):
    """From when on the PC used less than a quarter of one processor over 3 seconds: the work of starting is done."""
    for i, (at, used) in enumerate(load):
        later = next(((t, u) for t, u in load[i:] if t - at >= 3), None)
        if later and (later[1] - used) / (later[0] - at) < .25:
            return at
    return None


def boot(folder, shots, name):
    """Start, login screen, login, desktop."""
    pc, got = Pc(folder, SYSTEMS[name.split('-')[0]].get('zone', 'UTC')), {}
    try:
        login_there = lambda: bool(pc.hello()) and 'greeter' in pc.ask('for s in $(loginctl --no-legend | awk \'{print $1}\'); do loginctl show-session $s -p Class --value; done')
        frames, _, _ = pc.watch(8, 240, .2, login_there)
        age = float(pc.ask('cut -d" " -f1 /proc/uptime'))   # of Linux: so it began that long ago
        got['menu_s'] = pc.now() - age
        got['login_screen_s'] = finished(frames, 6, after=got['menu_s'], proof=shots and shots / f'{name}-proof-login')
        got['kernel_to_login_s'] = got['login_screen_s'] - got['menu_s']
        if shots:
            pc.shot(shots / f'{name}-1-login.png')
        for letter in PASSWORD:
            pc.key(letter)
        time.sleep(1)
        begin = pc.now()
        pc.cmd('send-key', keys=[{'type': 'qcode', 'data': 'ret'}])
        frames, moved, load = pc.watch(12, 180, .2, lambda: pc.ask('pgrep -x plasmashell >/dev/null && echo yes').strip() == 'yes')
        got['desktop_s'] = finished(frames, 6, bar=True, proof=shots and shots / f'{name}-proof-desktop') - begin
        got['desktop_last_change_s'] = moved - begin
        got['desktop_calm_s'] = (calm(load) or pc.now()) - begin
        got['power_to_desktop_s'] = got['login_screen_s'] + got['desktop_s']
        if shots:
            pc.shot(shots / f'{name}-2-desktop.png')
        return pc, got, begin
    except BaseException:
        pc.shot((shots or folder) / f'{name}-failed.png')
        pc.kill()
        raise


def kb(text):
    return {k: int(v) for k, v in re.findall(r'^(\w+):\s+(\d+) kB', text, re.M)}


def memory(text):
    m = kb(text)
    # as "free" counts it: without what can be given back at once. Shared memory (Shmem) is in Cached, but cannot be given back
    return {'used': (m['MemTotal'] - m['MemFree'] - m['Buffers'] - m['Cached'] - m['SReclaimable'] + m['Shmem']) / 1024, 'available': m['MemAvailable'] / 1024,
            'total': m['MemTotal'] / 1024, 'not_free': (m['MemTotal'] - m['MemFree']) / 1024}


def counters(text):
    """Processor time and how often it woke up, per program."""
    status, stat = text.split('#stat\n')
    tasks, wakes, time_, names = {}, collections.Counter(), {}, {}
    for pid, task, key, value in re.findall(r'^/proc/(\d+)/task/(\d+)/status:(\w+):\s+(.*)$', status, re.M):
        if key == 'Name':
            tasks[pid, task] = value
        elif key == 'voluntary_ctxt_switches':
            wakes[pid] += int(value)
    for line in stat.splitlines():
        if m := re.match(r'(\d+) \((.*)\) (.*)', line):
            f = m[3].split()
            time_[m[1]], names[m[1]] = (int(f[11]) + int(f[12])) / 100, m[2] if f[1] != '2' and m[1] != '2' else 'Linux itself'
    return time_, wakes, names


def idle(text, outside):
    before, a, b = text.split('#whole\n')
    b, after = b.split('/proc/', 1)
    numbers = lambda t: {l.split()[0]: [int(x) for x in l.split()[1:]] for l in t.splitlines() if l.strip()}
    a, b = numbers(a), numbers(b)
    delta = lambda k: b[k][0] - a[k][0]
    busy = lambda c: sum(c['cpu']) - c['cpu'][3] - c['cpu'][4] - sum(c['cpu'][8:10])   # without idle and waiting; guest time is in user time already
    (t0, w0, _), (t1, w1, names) = counters(before), counters('/proc/' + after)
    cpu, wakes = collections.Counter(), collections.Counter()
    for pid in t1:
        if pid in t0:
            cpu[names[pid]] += t1[pid] - t0[pid]
            wakes[names[pid]] += w1[pid] - w0[pid]
    return {'idle_cpu_s': (busy(b) - busy(a)) / 100, 'idle_cpu_outside_s': outside, 'interrupts_per_s': delta('intr') / 60, 'switches_per_s': delta('ctxt') / 60,
            'who_cpu': {k: round(v, 2) for k, v in cpu.most_common(14) if v > 0}, 'who_wakes_per_s': {k: round(v / 60, 1) for k, v in wakes.most_common(14) if v > 30}}


def programs(text):
    """Memory per program, memory used by several counted in parts (PSS)."""
    found = {}
    for line in text.splitlines():
        pid, size, *words = line.split()
        if words and 'compare-agent' not in line:
            base = words[0].rstrip(':').rsplit('/', 1)[-1]
            if base in ('bash', 'sh', 'python3', 'python') and len(words) > 1:
                base += ' ' + words[1].rsplit('/', 1)[-1]
            if base in ('bash', 'awk', 'tr', 'cut', 'base64'):   # the reading itself
                continue
            found[pid] = (base, int(size) / 1024)
    return found


def app(pc, unit, command, shot=None, weigh=False):
    """Opens a program and returns how long it took until its window had its content, and the memory of everything that it started."""
    before_programs = programs(pc.ask('pss')) if weigh else {}
    start = pc.frame()
    begin = pc.now()
    text = (HERE / 'inside.sh').read_text() + f'\nopen {unit} {command}\n'
    pc.agent.sendall(base64.b64encode(text.encode()) + b'\n')
    frames, moved, came = [], pc.now(), False
    while True:
        time.sleep(.05)
        frames.append(pc.frame())
        if len(frames) > 1 and differs(frames[-2][1], frames[-1][1]) > .003:
            moved = frames[-1][0]
        came = came or differs(start[1], frames[-1][1]) > .03
        if came and pc.now() - moved > 4:
            break
        if pc.now() - begin > 60:
            raise RuntimeError(f'{command}: no window')
    answer = pc.line(5)
    if answer and answer != '=':
        say(command, base64.b64decode(answer[1:]).decode(errors='replace'))
    took = {'s': finished(frames, 3, before=start[1], proof=shot and str(shot)[:-4]) - begin}
    if shot:
        pc.shot(shot)
    if weigh:
        now = programs(pc.ask('pss'))
        new = {pid: v for pid, v in now.items() if pid not in before_programs}
        took['mb'] = sum(size for _, size in new.values())
        took['parts'] = {f'{n} {pid}': round(size, 1) for pid, (n, size) in new.items()}
    return took


def measured(folder, shots, name, first_time):
    pc, got, begin = boot(folder, shots if first_time else None, name)
    wait = lambda until: time.sleep(max(0, begin + until - pc.now()))
    try:
        wait(30)
        got['memory_login'] = memory(pc.ask('mem'))
        wait(210)
        got['memory_rest'] = memory(pc.ask('mem'))
        used = pc.cpu()
        text = pc.ask('idle', 180)
        got.update(idle(text, pc.cpu() - used))
        pc.nudge()   # the screen must not lock itself during the rest
        found = programs(pc.ask('pss'))
        sums = collections.Counter()
        for base, size in found.values():
            sums[base] += size
        got['programs_mb'] = {k: round(v, 1) for k, v in sums.most_common()}
        got['programs_sum_mb'] = sum(sums.values())
        facts = dict(line.split(' ', 1) if ' ' in line else (line, '') for line in pc.ask('count').splitlines())
        got['processes'] = int(facts['processes'])
        got['services'] = len(facts['services'].split())
        got['user_services'] = len(facts['userservices'].split())
        got['facts'] = facts
        got['memory_emptied'] = memory(pc.ask('emptied'))
        if first_time:
            got['slow'] = pc.ask('slow')
            got['disk'] = pc.ask('disk', 300)
        for what in APPS:
            command = SYSTEMS[name][what]
            subprocess.run('sync; echo 3 > /proc/sys/vm/drop_caches', shell=True, check=True)
            pc.ask('emptied')
            pc.nudge()
            cold = app(pc, f'compare-{what}-cold', command, shots / f'{name}-3-{what}.png' if first_time else None)
            pc.ask(f'close compare-{what}-cold')
            pc.watch(3, 60, .2)
            warm = app(pc, f'compare-{what}-warm', command, weigh=True)
            pc.ask(f'close compare-{what}-warm')
            pc.watch(3, 60, .2)
            got[f'{what}_cold_s'], got[f'{what}_warm_s'], got[f'{what}_mb'], got[f'{what}_parts'] = cold['s'], warm['s'], warm['mb'], warm['parts']
        pc.off()
        return got
    except BaseException:
        pc.shot(shots / f'{name}-failed.png')
        pc.kill()
        raise


def prepare(folder, shots, name):
    """Update, then one login that does not count: both do things once."""
    pc, _, _ = boot(folder, shots, f'{name}-0-first')
    say(name, 'update')
    out = pc.ask(SYSTEMS[name]['update'] + '; echo "update: $?"', 1500)
    print('\n'.join(out.splitlines()[-14:]), flush=True)
    if 'update: 0' not in out:
        raise SystemExit('The update failed')
    pc.off()
    pc, _, begin = boot(folder, None, name)
    time.sleep(max(0, begin + 200 - pc.now()))
    pc.off()


def run(folder, starts):
    shots = folder / 'shots'
    shots.mkdir(exist_ok=True)
    result = {'date': time.strftime('%Y-%m-%d %H:%M UTC', time.gmtime()), 'starts': {s: [] for s in SYSTEMS},
              'processor': re.search(r'model name\s*: (.*)', Path('/proc/cpuinfo').read_text())[1],
              'qemu': subprocess.run(['qemu-system-x86_64', '--version'], capture_output=True, text=True).stdout.splitlines()[0]}
    for name in SYSTEMS:
        say(name, 'preparing')
        prepare(folder / name, shots, name)
    for n in range(starts):
        for name in SYSTEMS:
            got = measured(folder / name, shots, name, n == 0)
            result['starts'][name].append(got)
            say(f'start {n + 1} {name}: login screen {got["login_screen_s"]:.1f} s, desktop {got["desktop_s"]:.1f} s, used {got["memory_rest"]["used"]:.0f} MB, idle {got["idle_cpu_s"]:.2f} s')
            (folder / 'result.json').write_text(json.dumps(result, indent=1))


# what the table shows: where it is in a start, words, decimals, and what is better (-1 less, 1 more, 0 neither)
ROWS = [
    ('Starting', None, 0, 0),
    ('power_to_desktop_s', 'Switched on until the desktop is there, without typing (s)', 1, -1),
    ('menu_s', '- of it until Linux begins: PC and boot menu (s)', 1, -1),
    ('kernel_to_login_s', '- of it Linux until the login screen (s)', 1, -1),
    ('desktop_s', '- of it password entered until the desktop is drawn (s)', 1, -1),
    ('desktop_calm_s', 'Password entered until the processor is calm (s)', 1, -1),
    ('Memory', None, 0, 0),
    ('memory_login.used', 'Used 30 s after login, without caches (MB)', 0, -1),
    ('memory_rest.used', 'Used after 3 minutes of rest, without caches (MB)', 0, -1),
    ('memory_rest.available', 'Available after 3 minutes of rest (MB)', 0, 1),
    ('memory_emptied.not_free', 'In use after emptying all caches (MB)', 0, -1),
    ('programs_sum_mb', 'All programs together (PSS, MB)', 0, -1),
    ('Idle', None, 0, 0),
    ('processes', 'Programs running (processes)', 0, -1),
    ('services', 'Services of the system running', 0, -1),
    ('user_services', 'Services of the user running', 0, -1),
    ('idle_cpu_s', 'Processor time in one minute of rest (s)', 2, -1),
    ('idle_cpu_outside_s', 'The same seen from outside, with the virtual PC itself (s)', 2, -1),
    ('interrupts_per_s', 'Wake-ups of the processors per second (interrupts)', 0, -1),
    ('switches_per_s', 'Switches between programs per second', 0, -1),
    ('Drive', None, 0, 0),
    ('disk.system', 'The whole system, without downloaded packages (GB)', 1, -1),
    ('disk.downloads', 'Downloaded packages that pacman kept (GB)', 1, -1),
    ('disk.packages', 'Packages', 0, 0),
    ('Opening programs', None, 0, 0),
    *((f'{a}_{k}', f'{n}, {w}', d, -1) for a, n in (('files', 'File manager'), ('settings', 'System settings'), ('terminal', 'Terminal'))
      for k, w, d in (('cold_s', 'first time (s)', 2), ('warm_s', 'again (s)', 2), ('mb', 'memory (MB)', 0))),
]


def disk(text):
    head, rest = text.split('#sizes\n')
    sizes, versions = rest.split('#versions\n')
    got = {k: int(v or 0) for k, v in (l.split(' ', 1) for l in head.splitlines() if ' ' in l)}
    return {'system': (got['system'] - got['downloads']) / 1048576, 'downloads': got['downloads'] / 1048576, 'home': got['home'] / 1048576, 'journal': got['journal'] / 1048576,
            'packages': got['packages'], 'sizes': {l.split(' ', 1)[1]: int(l.split(' ', 1)[0]) for l in sizes.splitlines()}, 'versions': dict(l.split(' ', 1) for l in versions.splitlines())}


def values(starts, key):
    found = []
    for start in starts:
        value = start
        for part in key.split('.'):
            value = value.get(part) if isinstance(value, dict) else None
        if value is not None:
            found.append(value)
    return found


def verdict(a, b, better):
    """Better or worse only where it is clear: the middle values are more than 3 % apart and the starts of the two don't overlap."""
    x, y = statistics.median(a), statistics.median(b)
    if not better:
        return ''
    if abs(x - y) <= .03 * max(abs(x), abs(y)) or not (max(a) < min(b) or max(b) < min(a)):
        return 'about equal'
    return 'FloppaOS better' if (y > x) == (better > 0) else 'FloppaOS worse'


def table(paths):
    runs = [json.loads(Path(p).read_text()) for p in paths]
    out = []
    for r in runs:
        for starts in r['starts'].values():
            for s in starts:
                if isinstance(s.get('disk'), str):
                    s['disk'] = disk(s['disk'])
    line = lambda cells: out.append('| ' + ' | '.join(cells) + ' |')
    line(['', *(f'{SYSTEMS[s]["name"]}' + (f' (run {i + 1})' if len(runs) > 1 else '') for i in range(len(runs)) for s in SYSTEMS), *(f'Run {i + 1}' if len(runs) > 1 else 'Result' for i in range(len(runs)))])
    line(['---'] + ['---:'] * 2 * len(runs) + ['---'] * len(runs))
    for key, words, digits, better in ROWS:
        if words is None:
            line([f'**{key}**'] + [''] * 3 * len(runs))
            continue
        cells, ends = [], []
        for r in runs:
            pair = [values(r['starts'][s], key) for s in SYSTEMS]
            cells += [f'{statistics.median(v):.{digits}f}' + (f' ({min(v):.{digits}f} to {max(v):.{digits}f})' if len(v) > 1 else '') if v else '-' for v in pair]
            ends.append(verdict(*pair, better) if all(pair) else '')
        line([words, *cells, *ends])
    out += ['', 'The middle value of all starts, in brackets the lowest and the highest.']
    for i, r in enumerate(runs):
        last = {s: r['starts'][s][-1] for s in SYSTEMS}
        d = {s: r['starts'][s][0]['disk'] for s in SYSTEMS}
        both = d['arch']['versions'].keys() & d['floppaos']['versions'].keys()
        other = [f'{p} {d["arch"]["versions"][p]} / {d["floppaos"]["versions"][p]}' for p in sorted(both) if d['arch']['versions'][p] != d['floppaos']['versions'][p]]
        out += ['', f'### Run {i + 1}: {r["date"]}, {len(r["starts"]["arch"])} starts each, {r["processor"]}, {r["qemu"]}', '',
                f'Packages that both have: {len(both)}, in another version: {len(other)} {"; ".join(other[:20])}', '',
                f'Linux {d["arch"]["versions"].get("linux")} / {d["floppaos"]["versions"].get("linux")}, Plasma {d["arch"]["versions"].get("plasma-workspace")}, memory of the PC {last["arch"]["memory_rest"]["total"]:.0f} / {last["floppaos"]["memory_rest"]["total"]:.0f} MB, FloppaOS {d["floppaos"]["versions"].get("floppaos-common")}', '']
        for s in SYSTEMS:
            starts = r['starts'][s]
            middle = lambda k: collections.Counter({n: statistics.median([x[k].get(n, 0) for x in starts]) for n in {n for x in starts for n in x[k]}})
            short = lambda c, n, u: ', '.join(f'{k} {v:.{2 if u == " s" else 0}f}{u}' for k, v in c.most_common(n) if v)
            out += [f'<details><summary>{SYSTEMS[s]["name"]}: what is behind it</summary>', '', f'- Memory: {short(middle("programs_mb"), 30, " MB")}', f'- Processor in the minute: {short(middle("who_cpu"), 12, " s")}',
                    f'- Wakes up most often, per second: {short(middle("who_wakes_per_s"), 12, "")}', *(f'- {k}: {last[s]["facts"].get(k, "")}' for k in ('services', 'userservices', 'timers', 'swap', 'zram', 'start', 'failed', 'size', 'scale')),
                    *(f'- {a}: {short(collections.Counter(last[s][f"{a}_parts"]), 8, " MB")}' for a in APPS),
                    f'- Largest packages: {short(collections.Counter({k: v / 1024 for k, v in d[s]["sizes"].items()}), 25, " MB")}',
                    f'- Home folder {d[s]["home"] * 1024:.0f} MB, journal {d[s]["journal"] * 1024:.0f} MB', '', '```', r['starts'][s][0]['slow'].strip(), '```', '</details>', '']
        only = collections.Counter({k: v / 1024 for k, v in d['floppaos']['sizes'].items() if k not in both})
        less = collections.Counter({k: v / 1024 for k, v in d['arch']['sizes'].items() if k not in both})
        out += [f'Only in FloppaOS: {len(only)} packages, {sum(only.values()) / 1024:.1f} GB: ' + ', '.join(f'{k} {v:.0f}' for k, v in only.most_common(25)), '',
                f'Only in Arch: {len(less)} packages, {sum(less.values()) / 1024:.1f} GB: ' + ', '.join(f'{k} {v:.0f}' for k, v in less.most_common(25))]
    print('\n'.join(out))


if __name__ == '__main__':
    if sys.argv[1] == 'run':
        run(Path(sys.argv[2]).resolve(), int(sys.argv[3]) if len(sys.argv) > 3 else 5)
    else:
        table(sys.argv[2:])
