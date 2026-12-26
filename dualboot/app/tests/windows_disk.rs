//! The real thing on a real Windows, on a virtual disk made by .github/workflows/dualboot-app.yml:
//! download, shrink, partition, copy, clean up, remove. Needs admin rights and FLOPPA_TEST_DISK=<disk number>.
#![cfg(windows)]
use dualboot::{check, disk, efi, mft, pagefile, report, shrink, steps, GIB, MIB};
use std::path::Path;

fn hash(file: &str) -> String {
    disk::powershell(&format!("(Get-FileHash '{file}').Hash")).unwrap()
}

#[test]
#[ignore]
fn virtual_disk() {
    let n: u32 = std::env::var("FLOPPA_TEST_DISK").expect("FLOPPA_TEST_DISK").parse().unwrap();
    // The normal search must never offer a virtual or USB disk
    assert!(disk::probe(None).unwrap().drives.iter().all(|x| x.disk != n));
    whole_way_and_back(n, "T");
}

/// The mark for a check at the next start is set, counts only after a check, and the check takes it away.
#[test]
#[ignore]
fn check_at_next_start() {
    let dir = std::env::temp_dir().join("floppa-check-test");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!check::marked("T").unwrap() && !check::done_at_start(&dir, "T", check::now() + 5));
    check::at_next_start(&dir, "T").unwrap();
    std::thread::sleep(std::time::Duration::from_secs(2));
    let started = check::now(); // as if the PC was started now
    assert!(check::marked("T").unwrap() && !check::done_at_start(&dir, "T", started));
    println!("{}", disk::powershell("[string](Repair-Volume -DriveLetter T -OfflineScanAndFix)").unwrap());
    assert!(!check::marked("T").unwrap() && check::done_at_start(&dir, "T", started));
    assert!(!check::done_at_start(&dir, "T", started - 60)); // not started since
    no_errors("T");
}

/// The file list is put near the end of the drive, where Windows leaves it when shrinking, and moved away again.
#[test]
#[ignore]
fn file_list_in_the_way() {
    let n: u32 = std::env::var("FLOPPA_TEST_DISK").expect("FLOPPA_TEST_DISK").parse().unwrap();
    let drive = || disk::probe(Some(n)).unwrap().drives.into_iter().find(|d| d.letter == "T").unwrap();
    let before = hash("T:\\data.bin");
    mft::move_to_end("T").unwrap();
    let stuck = drive();
    println!("{stuck:#?}\n{}", steps::no_room(&stuck));
    assert!(steps::max_root(&stuck) == 0 && mft::is_mft(&stuck.blocked_by));
    let moved = steps::move_file_list(&stuck).unwrap();
    let free = drive();
    println!("moved {moved} bytes: {free:#?}");
    // The very start of the list never moves, so on this empty drive it is still the last thing Windows names
    assert!(moved > 0 && steps::max_root(&free) > 0 && free.min < stuck.min / 2);
    // Nothing left to move: says so instead of pretending
    assert!(steps::move_file_list(&free).is_err());
    assert_eq!(hash("T:\\data.bin"), before);
    no_errors("T");
}

/// More than Windows can do: it tries in steps, gives up, and the drive has its old size and all its files.
#[test]
#[ignore]
fn gives_the_old_size_back() {
    let n: u32 = std::env::var("FLOPPA_TEST_DISK").expect("FLOPPA_TEST_DISK").parse().unwrap();
    let before = hash("T:\\data.bin");
    mft::move_to_end("T").unwrap(); // the file list is in the way, as on the PC of report YPCBZW
    let d = disk::probe(Some(n)).unwrap().drives.into_iter().find(|d| d.letter == "T").unwrap();
    println!("{d:#?}");
    let e = shrink::shrink(&d, 20 * MIB, &|a, p| println!("{a} {p}")).unwrap_err();
    println!("{e:#}\n{}", shrink::notes());
    assert!(format!("{e:#}").contains("old size again") && !shrink::notes().is_empty());
    assert_eq!(disk::size_of(n, &d.guid).unwrap(), d.size);
    // the same drive, 60 GB smaller: gets there by moving the file list
    let to = d.size - 60 * GIB;
    shrink::shrink(&d, to, &|a, p| println!("{a} {p}")).unwrap();
    println!("{}", shrink::notes());
    assert_eq!(disk::size_of(n, &d.guid).unwrap(), to);
    disk::grow(n, &d.guid, d.size).unwrap();
    assert_eq!(hash("T:\\data.bin"), before);
    no_errors("T");
}

/// The same disk steps on the drive Windows is running from right now. Only on a throw-away PC (GitHub's). Its drive
/// is nearly full, so the partitions are smaller than the app ever makes them.
#[test]
#[ignore]
fn windows_own_drive() {
    let n: u32 = std::env::var("FLOPPA_TEST_C").expect("FLOPPA_TEST_C").parse().unwrap();
    // The app itself refuses this drive: too full
    let d = disk::probe(None).unwrap().drives.into_iter().find(|d| d.letter == "C").expect("drive C is offered");
    assert_eq!(d.disk, n);
    println!("{d:#?}");
    assert!(steps::max_root(&d) == 0 && steps::plan(&d, steps::MIN_ROOT).is_err());
    println!("{}", steps::no_room(&d));
    assert!(d.min_error.is_empty() && !d.blocked_by.is_empty(), "the file in the way was not found");

    let before = hash("C:\\data.bin");
    let end = (d.offset + d.size) / MIB * MIB;
    let (root_at, live_at) = (end - 2 * GIB, end - 3 * GIB);
    let small = (live_at - d.offset) / MIB * MIB;
    assert!(small >= d.min, "not even 3 GB can be freed");
    disk::resize(n, &d.guid, d.size, small).unwrap();
    let live = disk::create(n, live_at, GIB, disk::BASIC_TYPE).unwrap();
    let root = disk::create(n, root_at, 2 * GIB, disk::LINUX_TYPE).unwrap();
    let path = disk::format_live(n, &live).unwrap();
    std::fs::write(Path::new(&path).join("test.txt"), "ok").unwrap();
    assert_eq!(disk::size_of(n, &d.guid).unwrap(), small);
    assert_eq!(hash("C:\\data.bin"), before);
    no_errors("C");
    disk::delete(n, &root).unwrap();
    disk::delete(n, &live).unwrap();
    disk::grow(n, &d.guid, d.size).unwrap();
    assert_eq!(disk::size_of(n, &d.guid).unwrap(), d.size);
    assert_eq!(hash("C:\\data.bin"), before);
    no_errors("C");
}

fn no_errors(letter: &str) {
    let r = disk::powershell(&format!("[string](Repair-Volume -DriveLetter {letter} -Scan)")).unwrap();
    println!("drive check {letter}: {r}");
    assert_eq!(r, "NoErrorsFound");
}

fn whole_way_and_back(n: u32, letter: &str) {
    let pc = disk::probe(Some(n)).unwrap();
    println!("{pc:#?}");
    let d = pc.drives.iter().find(|d| d.letter == letter).expect("the test drive").clone();
    assert!(d.healthy && !d.locked && steps::max_root(&d) > 0);

    let data = format!("{}:\\data.bin", d.letter);
    let before = hash(&data);
    let dir = std::env::temp_dir().join("floppa-dualboot-test");
    let _ = std::fs::remove_dir_all(&dir);
    let nvram = pc.uefi;
    println!("UEFI start menu test: {nvram}");
    let esp = if pc.esp.is_empty() { "{99999999-8888-4777-8666-555555555555}".to_string() } else { pc.esp.clone() };
    let say = |a: &str, p: f32| {
        if p == 0.0 || p >= 1.0 {
            println!("{a} {p}")
        }
    };
    let mut s = steps::prepare(&dir, &d, &esp, 41 * GIB, vec![], None, nvram, &say).unwrap();
    println!("{s:#?}");
    assert!(s.ready);
    let (live, root) = (s.live.clone().unwrap(), s.root.clone().unwrap());
    let entry = std::fs::read_to_string(Path::new(&live.path).join("loader/entries/floppaos.conf")).unwrap();
    println!("{entry}");
    assert!(entry.contains(&format!("floppaos.size={}", root.size)));
    assert_eq!(hash(&data), before);
    no_errors(letter);
    assert_eq!(efi::has_entry(efi::ENTRY_NAME), nvram);
    if nvram {
        efi::boot_next(s.entry.unwrap()).unwrap();
        efi::cancel_boot_next(s.entry.unwrap()).unwrap();
    }
    // Twice is refused
    assert!(steps::prepare(&dir, &d, &esp, 41 * GIB, vec![], None, nvram, &say).is_err());
    // A partition that is not exactly ours is not deleted
    let wrong = disk::Part { size: root.size + MIB, ..root.clone() };
    assert!(disk::delete(n, &wrong).is_err());

    steps::clean_up(&dir, &mut s, nvram).unwrap();
    let size = disk::size_of(n, &d.guid).unwrap();
    assert!(size > d.size - root.size - 4 * MIB && size <= d.size - root.size, "{size}");
    assert!(!efi::has_entry(efi::ENTRY_NAME));

    let mut s = steps::load(&dir).unwrap().unwrap();
    steps::remove(&dir, &mut s, nvram, &say).unwrap();
    assert_eq!(disk::size_of(n, &d.guid).unwrap(), d.size);
    assert_eq!(hash(&data), before);
    no_errors(letter);
    assert!(steps::load(&dir).unwrap().is_none());
}

/// Turned off and put back exactly. Without the restart, so only the settings.
#[test]
#[ignore]
fn page_file() {
    let dir = std::env::temp_dir().join("floppa-pagefile-test");
    let _ = std::fs::remove_dir_all(&dir);
    let real = pagefile::current().unwrap();
    println!("page file now: {real:?}");
    let set = |v: &str| {
        disk::powershell(&format!("Set-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management' -Name PagingFiles -Type MultiString -Value ([string[]]@({v}))")).unwrap();
    };
    let auto = || disk::powershell("[string](Get-CimInstance Win32_ComputerSystem).AutomaticManagedPagefile").unwrap();
    for (value, left) in [("'?:\\pagefile.sys'", 0), ("'c:\\pagefile.sys 1024 2048','D:\\pagefile.sys 0 0'", 1), ("'C:\\pagefile.sys 0 0'", 0)] {
        set(value);
        let before = pagefile::current().unwrap();
        println!("{before:?} automatic: {}", auto());
        pagefile::turn_off(&dir, "C").unwrap();
        pagefile::turn_off(&dir, "C").unwrap(); // twice must not forget the first setting
        assert!(pagefile::is_off(&dir));
        let off = pagefile::current().unwrap();
        assert_eq!((off.paging_files.len(), off.hibernation), (left, false), "{off:?}");
        assert_eq!(auto(), "False");
        pagefile::restore(&dir).unwrap();
        assert_eq!(pagefile::current().unwrap(), before);
        assert!(!pagefile::is_off(&dir));
    }
    let list: Vec<String> = real.paging_files.iter().map(|f| format!("'{f}'")).collect();
    set(&list.join(","));
}

/// Deletes the test PC's change journal for real, the way the button does.
#[test]
#[ignore = "changes Windows settings; for a test PC only"]
fn change_journal() {
    // Windows may make a new journal at once, so compare which journal it is: the first line has its id
    let id = || disk::powershell("$o=& fsutil.exe usn queryjournal C:; if($LASTEXITCODE -eq 0){ [string]$o[0] }").unwrap_or_default();
    disk::powershell("& fsutil.exe usn createjournal m=33554432 a=4194304 C: | Out-Null").unwrap();
    let before = id();
    println!("journal before: {before}");
    assert!(!before.is_empty(), "no journal to delete");
    pagefile::delete_journal("C").unwrap();
    let after = id();
    println!("journal after: {after:?}");
    assert_ne!(before, after, "the old journal is still there");
}

/// Makes a restore point's copy of C: and deletes it, the way the button does.
#[test]
#[ignore = "changes Windows settings; for a test PC only"]
fn restore_points() {
    let count = || disk::powershell("[string]@(Get-CimInstance Win32_ShadowCopy).Count").unwrap().parse::<u32>().unwrap();
    disk::powershell("$r=([wmiclass]'Win32_ShadowCopy').Create('C:\\','ClientAccessible'); if($r.ReturnValue -ne 0){ throw $r.ReturnValue }").unwrap();
    assert!(count() > 0, "no copy to delete");
    pagefile::delete_restore_points("C").unwrap();
    assert_eq!(count(), 0);
}

/// The website takes a report and answers with its number.
#[test]
#[ignore]
fn report_arrives() {
    let t = report::text(&disk::Pc::default(), "automatic test, please ignore");
    println!("{t}\nnumber {}", report::send(&t).unwrap());
    assert!(!t.contains("Windows: unknown"));
}
