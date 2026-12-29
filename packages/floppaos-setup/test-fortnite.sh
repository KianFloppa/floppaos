#!/bin/bash
# Tests what "fortnite" reads and writes, with a made-up PC. The real start: tools/fortnite-test (virtual PC, Secure Boot).
set -u; cd "$(dirname "$0")" || exit; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
rustc --edition 2024 --test -o "$T.tests" fortnite.rs && "$T.tests" || exit 1; rm "$T.tests"
rustc --edition 2024 -D warnings -o "$T-status" fortnite.rs || exit 1; trap 'rm -rf "$T" "$T-status"' EXIT   # a name that ends in -status: the page's way to ask
FLOPPAOS_ROOT=$T python3 - <<'P'
import json, os, struct, subprocess, sys
from pathlib import Path
R = Path(os.environ["FLOPPAOS_ROOT"]); bad = 0
def ok(name, a, b=True):
    global bad
    print("ok   " if a == b else "FAIL ", name, "" if a == b else f": {a!r} is not {b!r}"); bad |= a != b
def status(): return json.loads(subprocess.run([str(R) + "-status"], capture_output=True, text=True, check=True).stdout)
def put(p, b): (R / p).parent.mkdir(parents=True, exist_ok=True); (R / p).write_bytes(b if isinstance(b, bytes) else b.encode())
def cert(cn):
    subprocess.run(["openssl", "req", "-new", "-x509", "-newkey", "rsa:2048", "-nodes", "-subj", f"/O=x/CN={cn}/", "-keyout", "/dev/null", "-out", R / "c", "-outform", "DER"], check=True, capture_output=True)
    d = (R / "c").read_bytes(); return bytes.fromhex("a159c0a5e494a74a87b5ab155c2bf072") + struct.pack("<III", 28 + 16 + len(d), 0, 16 + len(d)) + b"g" * 16 + d
s = status(); ok("an empty PC has nothing", [k for k, v in s.items() if v], [])
E = "sys/firmware/efi/efivars/"
put(E + "SecureBoot-8be4", b"\6\0\0\0\1"); put(E + "SetupMode-8be4", b"\6\0\0\0\0")
put(E + "MokListRT-605d", b"\6\0\0\0" + cert("fedoraca"))
put("sys/class/tpm/tpm0/tpm_version_major", "2\n"); put("sys/class/iommu/ivhd0/x", ""); put("sys/bus/pci/devices/a/class", "0x030000"); put("sys/bus/pci/devices/a/vendor", "0x1002")
s = status(); ok("AMD PC with Secure Boot", [k for k, v in s.items() if v], ["uefi", "secure_boot", "tpm", "iommu", "amd"])
put("sys/bus/pci/devices/b/class", "0x030000"); put("sys/bus/pci/devices/b/vendor", "0x10de"); put("sys/bus/pci/devices/b/device", "0x1b80"); ok("GTX 1080", [status()[k] for k in ("nvidia", "old_card")], [True, True])
put("sys/bus/pci/devices/b/device", "0x2882"); put(E + "db-d719", b"\6\0\0\0" + cert("Microsoft UEFI CA 2023")); s = status(); ok("RTX 4060, only the new key", (s["nvidia"], s["old_card"], s["no_start"]), (True, False, True))
put(E + "db-d719", b"\6\0\0\0" + cert("Microsoft Corporation UEFI CA 2011")); ok("RTX 4060, both", status()["no_start"], False)
put(E + "MokListRT-605d", b"\6\0\0\0" + cert("Fedora Secure Boot CA") + cert("FloppaOS Secure Boot key (pc, 2026)") + cert("DKMS module signing key"))
s = status(); ok("own and foreign keys", (s["own_key"], s["other_keys"]), (True, ["DKMS module signing key"]))
put("proc/cmdline", "quiet lockdown=integrity floppaos.fortnite=1"); put("sys/kernel/security/lockdown", "none [integrity] confidentiality"); put("sys/kernel/security/lsm", "lockdown,bpf"); put("proc/sys/kernel/kexec_load_disabled", "1")
for p, b in (("var/lib/floppaos-fortnite/error", 'no "room"\n\\ here\n'), ("var/lib/floppaos-secureboot/enroll-code", "1234\n"), ("var/lib/floppaos-secureboot/MOK.crt", ""), ("usr/bin/floppaos-secureboot", ""), ("usr/lib/floppaos-fortnite/vmlinuz", ""), ("sys/firmware/acpi/tables/DMAR", "")): put(p, b)
status(); put(E + "MokListRT-605d", b"\6\0\0\0" + cert("x")[:300]); status(); put(E + "MokListRT-605d", b"\6\0"); status()
s = status(); ok("running", all(s[k] for k in ("running", "lockdown", "kexec_off", "bpf")))
ok("changing something needs a known word", subprocess.run([str(R) + "-status", "x"], capture_output=True).returncode, 1)
sys.exit(bad)
P
