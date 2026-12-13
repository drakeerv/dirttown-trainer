//! Cross-platform process memory access for Dirt Town.
//!
//! Linux: reads `/proc/<pid>/maps` and `/proc/<pid>/mem` (works under Proton/Wine).
//! Windows: uses `ReadProcessMemory` / `WriteProcessMemory` and `VirtualQueryEx`.

use anyhow::Result;

pub fn find_pid() -> Result<u32> {
    imp::find_pid()
}

pub fn read(pid: u32, addr: u64, len: usize) -> Result<Vec<u8>> {
    imp::read(pid, addr, len)
}

pub fn write(pid: u32, addr: u64, data: &[u8]) -> Result<()> {
    imp::write(pid, addr, data)
}

/// Writable, readable regions. GPU device mappings are skipped on Linux.
pub fn writable_regions(pid: u32) -> Result<Vec<(u64, u64)>> {
    imp::writable_regions(pid)
}

#[cfg(target_os = "linux")]
mod imp {
    use anyhow::{bail, Context, Result};
    use std::fs;
    use std::os::unix::fs::FileExt;

    pub fn find_pid() -> Result<u32> {
        let mut best: Option<(u32, u64)> = None;
        for entry in fs::read_dir("/proc").context("reading /proc")? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let comm = fs::read_to_string(format!("/proc/{name}/comm")).unwrap_or_default();
            if comm.trim() != "dirttown.exe" {
                continue;
            }
            let pid: u32 = name.parse()?;
            let rss = fs::read_to_string(format!("/proc/{name}/statm"))
                .ok()
                .and_then(|s| {
                    s.split_whitespace()
                        .nth(1)
                        .and_then(|v| v.parse::<u64>().ok())
                })
                .unwrap_or(0);
            if best.map_or(true, |(_, r)| rss > r) {
                best = Some((pid, rss));
            }
        }
        match best {
            Some((pid, _)) => Ok(pid),
            None => bail!("Dirt Town is not running (no dirttown.exe process found)"),
        }
    }

    pub fn read(pid: u32, addr: u64, len: usize) -> Result<Vec<u8>> {
        let file = fs::File::open(format!("/proc/{pid}/mem"))
            .with_context(|| format!("opening /proc/{pid}/mem"))?;
        let mut buf = vec![0u8; len];
        file.read_exact_at(&mut buf, addr)
            .with_context(|| format!("reading {len} bytes at {addr:#x} in pid {pid}"))?;
        Ok(buf)
    }

    pub fn write(pid: u32, addr: u64, data: &[u8]) -> Result<()> {
        let file = fs::OpenOptions::new()
            .write(true)
            .open(format!("/proc/{pid}/mem"))
            .with_context(|| format!("opening /proc/{pid}/mem for writing"))?;
        file.write_all_at(data, addr)
            .with_context(|| format!("writing {} bytes at {addr:#x} in pid {pid}", data.len()))?;
        Ok(())
    }

    pub fn writable_regions(pid: u32) -> Result<Vec<(u64, u64)>> {
        let mut out = Vec::new();
        let maps = fs::read_to_string(format!("/proc/{pid}/maps"))
            .with_context(|| format!("reading /proc/{pid}/maps"))?;
        for line in maps.lines() {
            let mut parts = line.splitn(6, ' ');
            let range = parts.next().unwrap_or("");
            let perms = parts.next().unwrap_or("");
            let _offset = parts.next();
            let _dev = parts.next();
            let _inode = parts.next();
            let path = parts.next().unwrap_or("");
            let Some((start, end)) = range.split_once('-') else {
                continue;
            };
            if !perms.contains('r') || !perms.contains('w') {
                continue;
            }
            // GPU mappings are huge and never hold game data.
            if path.starts_with("/dev/") {
                continue;
            }
            let Ok(start) = u64::from_str_radix(start, 16) else {
                continue;
            };
            let Ok(end) = u64::from_str_radix(end, 16) else {
                continue;
            };
            if end > start {
                out.push((start, end));
            }
        }
        out.sort_by_key(|(s, _)| *s);
        Ok(out)
    }
}

#[cfg(windows)]
mod imp {
    use anyhow::{bail, Context, Result};
    use std::ffi::c_void;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Memory::{
        VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_EXECUTE_READWRITE,
        PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS, PAGE_READWRITE, PAGE_WRITECOPY,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ,
        PROCESS_VM_WRITE,
    };

    fn open_process(pid: u32) -> Result<HANDLE> {
        let access =
            PROCESS_QUERY_INFORMATION | PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
        unsafe { OpenProcess(access, false, pid) }
            .with_context(|| format!("OpenProcess({pid}) failed (run as administrator?)"))
    }

    pub fn find_pid() -> Result<u32> {
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
                .context("CreateToolhelp32Snapshot failed")?;
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut found = None;
            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    let name: String = entry
                        .szExeFile
                        .iter()
                        .take_while(|&&c| c != 0)
                        .map(|&c| char::from_u32(c as u32).unwrap_or('\0'))
                        .collect();
                    if name.eq_ignore_ascii_case("dirttown.exe") {
                        found = Some(entry.th32ProcessID);
                        break;
                    }
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snapshot);
            match found {
                Some(pid) => Ok(pid),
                None => bail!("Dirt Town is not running (no dirttown.exe process found)"),
            }
        }
    }

    pub fn read(pid: u32, addr: u64, len: usize) -> Result<Vec<u8>> {
        let handle = open_process(pid)?;
        let mut buf = vec![0u8; len];
        let result = unsafe {
            ReadProcessMemory(
                handle,
                addr as *const c_void,
                buf.as_mut_ptr() as *mut c_void,
                len,
                None,
            )
        };
        let _ = unsafe { CloseHandle(handle) };
        result.with_context(|| format!("ReadProcessMemory at {addr:#x} failed"))?;
        Ok(buf)
    }

    pub fn write(pid: u32, addr: u64, data: &[u8]) -> Result<()> {
        let handle = open_process(pid)?;
        let result = unsafe {
            WriteProcessMemory(
                handle,
                addr as *const c_void,
                data.as_ptr() as *const c_void,
                data.len(),
                None,
            )
        };
        let _ = unsafe { CloseHandle(handle) };
        result.with_context(|| format!("WriteProcessMemory at {addr:#x} failed"))?;
        Ok(())
    }

    pub fn writable_regions(pid: u32) -> Result<Vec<(u64, u64)>> {
        let handle = open_process(pid)?;
        let mut out = Vec::new();
        let mut addr: usize = 0;
        loop {
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            let written = unsafe {
                VirtualQueryEx(
                    handle,
                    Some(addr as *const c_void),
                    &mut info,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };
            if written == 0 {
                break;
            }
            let size = info.RegionSize as usize;
            if size == 0 {
                break;
            }
            let protect = info.Protect.0;
            let writable = (protect
                & (PAGE_READWRITE.0
                    | PAGE_WRITECOPY.0
                    | PAGE_EXECUTE_READWRITE.0
                    | PAGE_EXECUTE_WRITECOPY.0))
                != 0;
            let blocked = (protect & (PAGE_GUARD.0 | PAGE_NOACCESS.0)) != 0;
            if info.State == MEM_COMMIT && writable && !blocked {
                let start = info.BaseAddress as usize as u64;
                out.push((start, start + size as u64));
            }
            let next = addr.saturating_add(size);
            if next <= addr {
                break;
            }
            addr = next;
        }
        let _ = unsafe { CloseHandle(handle) };
        out.sort_by_key(|(s, _)| *s);
        Ok(out)
    }
}
