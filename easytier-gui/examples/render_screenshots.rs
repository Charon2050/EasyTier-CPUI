use std::fs;
use std::path::{Path, PathBuf};

use cpui::{Context, Offscreen};
use easytier_gui::demo::build_demo_app;
use easytier_gui::i18n::Language;
use easytier_gui::theme::{ThemeMode, dark_theme, light_theme};

struct ShotSpec<'a> {
    name: &'a str,
    width: f32,
    height: f32,
    scale: f32,
    theme_mode: ThemeMode,
    lang: Language,
    empty: bool,
    custom_titlebar: bool,
}

fn render_shot(out_dir: &Path, spec: ShotSpec<'_>) {
    let mut app = build_demo_app(spec.theme_mode, spec.lang, spec.empty, spec.custom_titlebar);
    let theme = match spec.theme_mode {
        ThemeMode::Dark => dark_theme(),
        _ => light_theme(),
    };
    let mut ctx = Context::new(theme);
    let mut target = Offscreen::new(spec.width, spec.height, spec.scale).expect("offscreen target");

    // Run 3 frames so layout, theme, and transitions settle cleanly
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }

    let snap = target.snapshot();
    let mut rgba = Vec::with_capacity((snap.width * snap.height * 4) as usize);
    for &px in &snap.pixels {
        let a = ((px >> 24) & 0xff) as u8;
        let r = ((px >> 16) & 0xff) as u8;
        let g = ((px >> 8) & 0xff) as u8;
        let b = (px & 0xff) as u8;
        rgba.extend_from_slice(&[r, g, b, a]);
    }

    let raw_path = out_dir.join(format!("{}.rgba", spec.name));
    let meta_path = out_dir.join(format!("{}.meta", spec.name));
    fs::write(&raw_path, &rgba).expect("write rgba");
    fs::write(&meta_path, format!("{} {}", snap.width, snap.height)).expect("write meta");
    println!(
        "Rendered {}: {}x{} -> {}",
        spec.name,
        snap.width,
        snap.height,
        raw_path.display()
    );
}

fn main() {
    let out_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/screenshots"));
    fs::create_dir_all(&out_dir).expect("create output dir");

    for spec in [
        ShotSpec {
            name: "desktop-light",
            width: 1180.0,
            height: 760.0,
            scale: 2.0,
            theme_mode: ThemeMode::Light,
            lang: Language::ZhCn,
            empty: false,
            custom_titlebar: true,
        },
        ShotSpec {
            name: "desktop-dark",
            width: 1180.0,
            height: 760.0,
            scale: 2.0,
            theme_mode: ThemeMode::Dark,
            lang: Language::ZhCn,
            empty: false,
            custom_titlebar: true,
        },
        ShotSpec {
            name: "desktop-empty",
            width: 1120.0,
            height: 720.0,
            scale: 2.0,
            theme_mode: ThemeMode::Light,
            lang: Language::ZhCn,
            empty: true,
            custom_titlebar: true,
        },
        ShotSpec {
            name: "mobile-dark",
            width: 412.0,
            height: 860.0,
            scale: 2.0,
            theme_mode: ThemeMode::Dark,
            lang: Language::ZhCn,
            empty: false,
            custom_titlebar: false,
        },
        ShotSpec {
            name: "desktop-light-en",
            width: 1180.0,
            height: 760.0,
            scale: 2.0,
            theme_mode: ThemeMode::Light,
            lang: Language::EnUs,
            empty: false,
            custom_titlebar: true,
        },
    ] {
        render_shot(&out_dir, spec);
    }
}
