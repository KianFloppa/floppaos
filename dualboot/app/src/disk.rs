// SPDX-License-Identifier: GPL-3.0-or-later
//! Everything about disks goes through Windows' own Storage commands (PowerShell). Partitions are always
//! looked up by their unique id, never by number or letter alone.
use anyhow::{bail, ensure, Context, Result};
use base64::Engine;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::process::Command;

pub const LINUX_TYPE: &str = "{0fc63daf-8483-4772-8e79-3d69d8477de4}";
pub const BASIC_TYPE: &str = "{ebd0a0a2-b9e5-4433-87c0-68b6b72699c7}";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pc {
    pub uefi: bool,
    pub secure_boot: bool,
    pub ram: u64,
    pub gpus: Vec<String>,
    pub on_battery: bool,
    pub esp: String,
    pub esp_free: u64,
    /// Windows did not say whether BitLocker is on
    pub bitlocker_unknown: bool,
    pub drives: Vec<Drive>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Drive {
    pub disk: u32,
    pub name: String,
    pub letter: String,
    pub guid: String,
    pub offset: u64,
    pub size: u64,
    /// The smallest size Windows can shrink it to
    pub min: u64,
    /// Windows did not say how far it can shrink the drive, and why
    pub min_error: String,
    /// The last file Windows cannot move, when it told us
    pub blocked_by: String,
    pub free: u64,
    pub healthy: bool,
    /// BitLocker protection is on
    pub locked: bool,
    pub sector: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Part {
    pub guid: String,
    pub number: u32,
    pub offset: u64,
    pub size: u64,
    /// \\?\Volume{...}\ for the installer partition, empty for the Linux one
    pub path: String,
}

pub fn powershell(script: &str) -> Result<String> {
    let full = format!(
        "$ErrorActionPreference='Stop';$ProgressPreference='SilentlyContinue';\
         [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false);\
         try{{\n{script}\n}}catch{{[Console]::Error.WriteLine($_.Exception.Message);exit 1}}"
    );
    let utf16: Vec<u8> = full.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand"])
        .arg(base64::engine::general_purpose::STANDARD.encode(utf16));
    cmd.env_remove("PSModulePath"); // PowerShell 7's value hides Windows PowerShell's own commands
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let out = cmd.output().context("could not start PowerShell")?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        bail!("{}", text.lines().find(|l| !l.trim().is_empty() && !l.starts_with("#<")).unwrap_or("Windows refused the change").trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn ask<T: DeserializeOwned>(script: &str) -> Result<T> {
    let text = powershell(script)?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).with_context(|| format!("unexpected answer from Windows: {text}"))
}

/// Ids go into PowerShell text, so they may only look like ids.
fn safe(guid: &str) -> Result<String> {
    crate::efi::guid_bytes(guid)?;
    ensure!(guid.chars().all(|c| c.is_ascii_hexdigit() || "{}-".contains(c)), "bad partition id");
    Ok(guid.to_ascii_lowercase())
}

/// `disk`: only this disk, also a virtual one (tests).
pub fn probe(disk: Option<u32>) -> Result<Pc> {
    let filter = match disk {
        Some(n) => format!("$_.Number -eq {n}"),
        None => "$_.BusType -notin 'USB','Spaces','File Backed Virtual','SD','MMC','iSCSI'".into(),
    };
    let mut pc: Pc = ask(&format!(
        r#"
$sb=(Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State' -Name UEFISecureBootEnabled -EA SilentlyContinue).UEFISecureBootEnabled
$esp=Get-Partition | Where-Object {{ $_.IsSystem -and $_.GptType -eq '{{c12a7328-f81f-11d2-ba4b-00a0c93ec93b}}' }} | Select-Object -First 1
$espFree=0; if($esp){{ try{{ $espFree=[uint64](Get-Volume -Partition $esp).SizeRemaining }}catch{{}} }}
$enc=@{{}}; $unk=$false
try{{ Get-CimInstance -Namespace root\cimv2\Security\MicrosoftVolumeEncryption -ClassName Win32_EncryptableVolume | ForEach-Object {{ if($_.DriveLetter){{ $enc[$_.DriveLetter.Substring(0,1)]=$_.ProtectionStatus }} }} }}catch{{ $unk=Test-Path "$env:windir\System32\manage-bde.exe" }}
$drives=@()
foreach($d in (Get-Disk | Where-Object {{ $_.PartitionStyle -eq 'GPT' -and -not $_.IsOffline -and -not $_.IsReadOnly -and ({filter}) }})){{
 foreach($p in (Get-Partition -DiskNumber $d.Number | Where-Object {{ [int][char]$_.DriveLetter -gt 64 -and $_.GptType -eq '{BASIC_TYPE}' }})){{
  $v=Get-Volume -Partition $p
  if($v.FileSystem -ne 'NTFS'){{ continue }}
  $l=[string]$p.DriveLetter
  $min=$p.Size; $minErr=''; $file=''; $t=(Get-Date).AddSeconds(-2)
  try{{ $min=(Get-PartitionSupportedSize -DiskNumber $d.Number -PartitionNumber $p.PartitionNumber).SizeMin }}catch{{ $minErr=[string]$_.Exception.Message }}
  # Windows writes the last file it cannot move to its event log (259); the text is translated, the file name is not
  try{{ foreach($e in (Get-WinEvent -FilterHashtable @{{LogName='Application';Id=259;StartTime=$t}} -EA Stop)){{ if($e.Message -match "\($l`:\)" -and $e.Message -match '(\\[^\r\n]*?)::?\$'){{ $file=$Matches[1]; break }} }} }}catch{{}}
  $drives+=@{{ disk=$d.Number; name=[string]$d.FriendlyName; letter=$l; guid=[string]$p.Guid; offset=$p.Offset; size=$p.Size; min=$min; minError=$minErr; blockedBy=$file; free=$v.SizeRemaining; healthy=([string]$v.HealthStatus -eq 'Healthy'); locked=($enc[$l] -ne $null -and $enc[$l] -ne 0); sector=$d.LogicalSectorSize }}
 }}
}}
$bat=@(Get-CimInstance Win32_Battery -EA SilentlyContinue | Where-Object {{ $_.BatteryStatus -eq 1 }}).Count -gt 0
@{{ secureBoot=($sb -eq 1); ram=[uint64](Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory; gpus=@(Get-CimInstance Win32_VideoController | ForEach-Object {{ [string]$_.Name }}); onBattery=$bat; esp=[string]$esp.Guid; espFree=$espFree; bitlockerUnknown=$unk; drives=@($drives) }} | ConvertTo-Json -Depth 4 -Compress
"#
    ))?;
    pc.uefi = crate::efi::is_uefi();
    Ok(pc)
}

/// Windows reads through the file system without changing it. A damaged one must not be made smaller.
pub fn check_filesystem(letter: &str) -> Result<()> {
    ensure!(letter.len() == 1 && letter.chars().all(|c| c.is_ascii_alphabetic()), "bad drive letter");
    let found = powershell(&format!("[string](Repair-Volume -DriveLetter {letter} -Scan)"))
        .with_context(|| format!("Drive {letter}: could not be checked for errors. Nothing was changed"))?;
    ensure!(found == "NoErrorsFound", "Windows found errors on drive {letter}: ({found}). Nothing was changed. Open Terminal (Admin), type chkdsk {letter}: /f, restart the PC and try again.");
    Ok(())
}

fn by_id(disk: u32, guid: &str) -> Result<String> {
    Ok(format!(
        "$p=@(Get-Partition -DiskNumber {disk} | Where-Object {{ $_.Guid -eq '{}' }}); if($p.Count -ne 1){{ throw 'The partition was not found on the disk.' }}; $p=$p[0]\n",
        safe(guid)?
    ))
}

/// Changes the size of a Windows partition, only when it still has the size we expect.
pub fn resize(disk: u32, guid: &str, from: u64, to: u64) -> Result<()> {
    powershell(&format!(
        "{}if($p.Size -ne {from}){{ throw 'The drive has changed in the meantime. Start again.' }}\nResize-Partition -InputObject $p -Size {to}",
        by_id(disk, guid)?
    ))?;
    Ok(())
}

pub fn size_of(disk: u32, guid: &str) -> Result<u64> {
    ask(&format!("{}[string]$p.Size", by_id(disk, guid)?))
}

/// Grows a Windows partition into the free space behind it, up to `to`.
pub fn grow(disk: u32, guid: &str, to: u64) -> Result<()> {
    powershell(&format!(
        "{}$max=(Get-PartitionSupportedSize -DiskNumber {disk} -PartitionNumber $p.PartitionNumber).SizeMax\n$to=[Math]::Min([uint64]{to},[uint64]$max)\nif($to -gt $p.Size){{ Resize-Partition -InputObject $p -Size $to }}",
        by_id(disk, guid)?
    ))?;
    Ok(())
}

/// Makes a partition at exactly this place. The place must be free, or Windows refuses.
pub fn create(disk: u32, offset: u64, size: u64, kind: &str) -> Result<Part> {
    ask(&format!(
        "$n=New-Partition -DiskNumber {disk} -Offset {offset} -Size {size} -GptType '{}'\n\
         $p=Get-Partition -DiskNumber {disk} | Where-Object {{ $_.Offset -eq {offset} }}\n\
         @{{ guid=[string]$p.Guid; number=$p.PartitionNumber; offset=$p.Offset; size=$p.Size; path='' }} | ConvertTo-Json -Compress",
        safe(kind)?
    ))
}

/// Formats the installer partition we just made as FAT32 and returns its path.
pub fn format_live(disk: u32, part: &Part) -> Result<String> {
    let path = powershell(&format!(
        "{}if($p.Size -ne {} -or $p.Offset -ne {}){{ throw 'The new partition is not where it should be.' }}\n\
         $v=Format-Volume -Partition $p -FileSystem FAT32 -NewFileSystemLabel FLOPPASETUP -Force -Confirm:$false\n(Get-Volume -Partition $p).Path",
        by_id(disk, &part.guid)?, part.size, part.offset
    ))?;
    ensure!(path.starts_with(r"\\?\Volume{"), "Windows did not give the new partition a path");
    Ok(path)
}

/// Deletes one of our own partitions. Fine if it is already gone. "More space for FloppaOS" (docs/more-space.md)
/// makes FloppaOS's partition start earlier; its id and its end stay the same.
pub fn delete(disk: u32, part: &Part) -> Result<()> {
    powershell(&format!(
        "$p=@(Get-Partition -DiskNumber {disk} | Where-Object {{ $_.Guid -eq '{3}' }}); if($p.Count -eq 0){{ exit 0 }}; $p=$p[0]\n\
         $same=($p.Offset -eq {0} -and $p.Size -eq {1})\n\
         $grown=($p.Offset -lt {0} -and $p.Offset+$p.Size -eq {2} -and $p.GptType -eq '{{0fc63daf-8483-4772-8e79-3d69d8477de4}}')\n\
         if(-not ($same -or $grown) -or $p.IsBoot -or $p.IsSystem){{ throw 'The partition is not the one this app made. It was not deleted.' }}\n\
         Remove-Partition -InputObject $p -Confirm:$false",
        part.offset, part.size, part.offset + part.size, safe(&part.guid)?
    ))?;
    Ok(())
}

/// The EFI partition's path, to remove FloppaOS's folder from it.
pub fn esp_path(guid: &str) -> Result<String> {
    powershell(&format!(
        "$p=Get-Partition | Where-Object {{ $_.Guid -eq '{}' -and $_.IsSystem }}; if(-not $p){{ throw 'The EFI partition was not found.' }}\n(Get-Volume -Partition $p).Path",
        safe(guid)?
    ))
}

fn bitlocker(letter: &str, what: &str) -> Result<()> {
    ensure!(letter.len() == 1 && letter.chars().all(|c| c.is_ascii_uppercase()), "bad drive letter");
    powershell(&format!("$o=& manage-bde.exe {what} 2>&1; if($LASTEXITCODE -ne 0){{ throw ($o -join ' ') }}").replace("%", letter))?;
    Ok(())
}
pub fn pause_bitlocker(letter: &str) -> Result<()> {
    bitlocker(letter, "-protectors -disable %: -RebootCount 0")
}
pub fn resume_bitlocker(letter: &str) -> Result<()> {
    bitlocker(letter, "-protectors -enable %:")
}

pub fn restart(into_settings: bool) -> Result<()> {
    powershell(if into_settings {
        "& shutdown.exe /r /fw /t 0; if($LASTEXITCODE -ne 0){ throw 'This PC cannot open its settings from Windows. Restart and press Del or F2 instead.' }"
    } else {
        "& shutdown.exe /r /t 0; if($LASTEXITCODE -ne 0){ throw 'Windows did not restart. Please restart it yourself.' }"
    })?;
    Ok(())
}
