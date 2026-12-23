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

/// Ensures the officially signed WireGuard `wintun.dll` is discoverable by `LoadLibraryW("wintun.dll")`
/// even when running as a standalone single-file portable executable.
///
/// Without `wintun.dll` on the DLL search path, `rust-tun`'s `get_dll_absolute_path` calls
/// `GetModuleFileNameW(NULL, ...)` after `LoadLibraryW` fails, accidentally checking the unsigned
/// `easytier-gui.exe` and surfacing `TunDeviceError: rust tun error The file is not signed.`.
pub fn ensure_wintun_dll() -> io::Result<PathBuf> {
    // 1. If a valid signed wintun.dll already sits next to the executable (e.g. installed edition),
    //    Windows' standard DLL search order will load it first.
    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        let beside = exe_dir.join("wintun.dll");
        if matches_embedded(&beside) {
            return Ok(beside);
        }
    }

    // 2. Otherwise extract the embedded signed wintun.dll into a user-writable runtime directory
    //    (keeping the portable exe's own folder completely clean) and register it via SetDllDirectoryW.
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

    Err(last_err.unwrap_or_else(|| io::Error::other("failed to provision wintun.dll")))
}

fn matches_embedded(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() != WINTUN_DLL_BYTES.len() as u64 {
        return false;
    }
    fs::read(path).is_ok_and(|existing| existing == WINTUN_DLL_BYTES)
}

fn write_and_register(dir: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let dll_path = dir.join("wintun.dll");

    if !matches_embedded(&dll_path) {
        let tmp_path = dir.join(format!("wintun.{}.tmp", std::process::id()));
        fs::write(&tmp_path, WINTUN_DLL_BYTES)?;
        if let Err(rename_err) = fs::rename(&tmp_path, &dll_path) {
            let _ = fs::remove_file(&tmp_path);
            // Another instance may have locked/populated the exact same file concurrently.
            if !matches_embedded(&dll_path) {
                return Err(rename_err);
            }
        }
    }

    set_dll_directory(dir)?;
    Ok(dll_path)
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
    fn embedded_wintun_extracts_and_loads() {
        let path = ensure_wintun_dll().expect("ensure_wintun_dll should succeed");
        assert!(path.exists(), "wintun.dll should exist at {path:?}");
        assert!(matches_embedded(&path));

        let name: Vec<u16> = OsStr::new("wintun.dll")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `name` is a valid NUL-terminated UTF-16 DLL name.
        let handle = unsafe { LoadLibraryW(PCWSTR(name.as_ptr())) }
            .expect("LoadLibraryW(\"wintun.dll\") must succeed after ensure_wintun_dll");
        assert!(!handle.is_invalid());
        // SAFETY: `handle` was returned by `LoadLibraryW`.
        let _ = unsafe { FreeLibrary(handle) };
    }
}
