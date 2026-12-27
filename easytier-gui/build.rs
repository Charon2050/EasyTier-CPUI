use std::env;

fn main() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    if target_os == "windows" {
        if target_arch == "x86" || target_arch == "x86_64" {
            thunk::thunk();
        }
        // Delay-load packet.dll (used optionally by pnet_datalink) so standalone portable builds
        // start cleanly on machines without WinPcap/Npcap, while wintun_embed provisions Packet.dll
        // into the DLL search path before any network instance starts.
        if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            println!("cargo:rustc-link-lib=delayimp");
            println!("cargo:rustc-link-arg-bin=easytier-gui=/DELAYLOAD:packet.dll");
        }
    }

    #[cfg(windows)]
    if target_os == "windows" {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("icons/icon.ico");
        res.set("ProductName", "EasyTier");
        res.set("FileDescription", "EasyTier Mesh VPN Client");
        if let Err(err) = res.compile() {
            println!("cargo:warning=failed to embed Windows icon resource: {err}");
        }
    }
}
