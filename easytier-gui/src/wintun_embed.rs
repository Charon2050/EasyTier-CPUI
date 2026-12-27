use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows::Win32::System::LibraryLoader::SetDllDirectoryW;
use windows::core::PCWSTR;

#[cfg(target_arch = "x86_64")]
const WINTUN_DLL_BYTES: &[u8] = include_bytes!("../../easytier/third_party/x86_64/wintun.dll");
#[cfg(target_arch = "aarch64")]
const WINTUN_DLL_BYTES: &[u8] = include_bytes!("../../easytier/third_party/arm64/wintun.dll");
#[cfg(target_arch = "x86")]
const WINTUN_DLL_BYTES: &[u8] = include_bytes!("../../easytier/third_party/i686/wintun.dll");

#[cfg(target_arch = "x86_64")]
const PACKET_DLL_BYTES: &[u8] = include_bytes!("../../easytier/third_party/x86_64/Packet.dll");
#[cfg(target_arch = "aarch64")]
const PACKET_DLL_BYTES: &[u8] = include_bytes!("../../easytier/third_party/arm64/Packet.dll");
#[cfg(target_arch = "x86")]
const PACKET_DLL_BYTES: &[u8] = include_bytes!("../../easytier/third_party/i686/Packet.dll");

const RUNTIME_DLLS: &[(&str, &[u8])] = &[
    ("wintun.dll", WINTUN_DLL_BYTES),
    ("Packet.dll", PACKET_DLL_BYTES),
];

/// Ensures the officially signed WireGuard `wintun.dll` and WinPcap/Npcap `Packet.dll` are
/// discoverable by `LoadLibraryW` even when running as a standalone single-file portable binary.
///
/// - Without `wintun.dll` on the DLL search path, `rust-tun` accidentally runs `WinVerifyTrust`
///   against the unsigned `easytier-gui.exe` and errors with `The file is not signed.`.
/// - `packet.dll` is linked via `/DELAYLOAD:packet.dll` so startup never fails on clean Windows
///   machines, and provisioning `Packet.dll` here guarantees optional raw-packet features work too.
pub fn ensure_wintun_dll() -> io::Result<PathBuf> {
    // 1. If all runtime DLLs already sit next to the executable (e.g. installed edition),
    //    Windows' standard DLL search order loads them directly.
    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        let all_present = RUNTIME_DLLS
            .iter()
            .all(|(name, bytes)| matches_embedded(&exe_dir.join(name), bytes));
        if all_present {
            return Ok(exe_dir.join("wintun.dll"));
        }
    }

    // 2. Otherwise extract missing runtime DLLs into a user-writable runtime directory
    //    (keeping the portable exe's own folder completely clean) and register via SetDllDirectoryW.
    let mut candidates = Vec::with_capacity(2);
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("EasyTier").join("runtime"));
    }
    candidates.push(std::env::temp_dir().join("easytier-cpui-runtime"));

    let mut last_err: Option<io::Error> = None;
    for dir in candidates {
        match write_and_register(&dir) {
            Ok(path) => return Ok(path),
            Err(err) => last_err = Some(err),
        }
    }

    Err(last_err.unwrap_or_else(|| io::Error::other("failed to provision Windows runtime DLLs")))
}

fn matches_embedded(path: &Path, expected: &[u8]) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() != expected.len() as u64 {
        return false;
    }
    fs::read(path).is_ok_and(|existing| existing == expected)
}

fn write_and_register(dir: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;

    for &(name, bytes) in RUNTIME_DLLS {
        let dll_path = dir.join(name);
        if !matches_embedded(&dll_path, bytes) {
            let tmp_path = dir.join(format!("{name}.{}.tmp", std::process::id()));
            fs::write(&tmp_path, bytes)?;
            if let Err(rename_err) = fs::rename(&tmp_path, &dll_path) {
                let _ = fs::remove_file(&tmp_path);
                // Another running instance may have already populated and locked this exact DLL.
                if !matches_embedded(&dll_path, bytes) {
                    return Err(rename_err);
                }
            }
        }
    }

    set_dll_directory(dir)?;
    Ok(dir.join("wintun.dll"))
}

fn set_dll_directory(dir: &Path) -> io::Result<()> {
    let wide: Vec<u16> = OsStr::new(dir)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is a valid NUL-terminated UTF-16 path that lives across the FFI call.
    unsafe { SetDllDirectoryW(PCWSTR(wide.as_ptr())) }
        .map_err(|e| io::Error::other(format!("SetDllDirectoryW failed: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::FreeLibrary;
    use windows::Win32::System::LibraryLoader::LoadLibraryW;

    #[test]
    fn embedded_runtime_dlls_extract_and_load() {
        let wintun_path = ensure_wintun_dll().expect("ensure_wintun_dll should succeed");
        let dir = wintun_path.parent().expect("runtime dir");

        for &(name, bytes) in RUNTIME_DLLS {
            let full = dir.join(name);
            assert!(full.exists(), "{name} should exist at {full:?}");
            assert!(matches_embedded(&full, bytes));

            let wide_name: Vec<u16> = OsStr::new(name)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            // SAFETY: `wide_name` is a valid NUL-terminated UTF-16 DLL name.
            let handle = unsafe { LoadLibraryW(PCWSTR(wide_name.as_ptr())) }
                .unwrap_or_else(|e| panic!("LoadLibraryW(\"{name}\") must succeed: {e}"));
            assert!(!handle.is_invalid());
            // SAFETY: `handle` was returned by `LoadLibraryW`.
            let _ = unsafe { FreeLibrary(handle) };
        }
    }
}
