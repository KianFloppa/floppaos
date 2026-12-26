import socket, struct, sys, time
if sys.argv[1] == "server":
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.bind(("0.0.0.0", 7000))
    while True:
        d, a = s.recvfrom(500); s.sendto(d, a)
sec, mark = int(sys.argv[2]), sys.argv[3] == "1"
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.setblocking(False)
if mark: s.setsockopt(socket.IPPROTO_IP, socket.IP_TOS, 184)
t0 = time.perf_counter(); sent = 0; got = []
while (now := time.perf_counter()) < t0 + sec + 1:
    if now >= t0 + sent / 60 and now < t0 + sec:
        s.sendto(struct.pack("d", now) + b"x" * 150, ("10.0.2.2", 7000)); sent += 1
    try:
        while True: got.append((time.perf_counter() - struct.unpack("d", s.recv(500)[:8])[0]) * 1000)
    except BlockingIOError: time.sleep(0.0005)
got.sort(); print(f"{sum(got)/len(got):.1f}, {got[int(len(got)*.99)-1]:.1f}, {got[-1]:.1f}, {100*(sent-len(got))/sent:.1f}")
