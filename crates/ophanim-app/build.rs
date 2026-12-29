//! 1. Generates `icons.rs` in OUT_DIR: an `Icon` enum with one variant per SVG in
//!    `assets/icons/carbon/`, each made white so it can be tinted at draw time.
//! 2. On Windows, embeds the icon, the manifest (per-monitor-v2 DPI) and version
//!    info, and has the exe load Windows' libraries from Windows' own folder only.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let assets = manifest_dir.join("../../assets");
    generate_icons(&assets);
    embed_windows_resources(&manifest_dir, &assets);
    load_from_windows_only();
}

/// Windows looks beside an exe first for the libraries it needs, but for a few. Ophanim is run
/// from wherever it was unpacked, as in Downloads, where a web page may have put a file with
/// such a name: 0x800 is `LOAD_LIBRARY_SEARCH_SYSTEM32`, for all that the exe names itself.
fn load_from_windows_only() {
    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|v| v == "msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
}

fn generate_icons(assets: &Path) {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    let folder = assets.join("icons/carbon");
    println!("cargo:rerun-if-changed={}", folder.display());
    let entries = fs::read_dir(&folder).expect("the icon folder exists");
    files.extend(entries.filter_map(|e| {
        let path = e.ok()?.path();
        let stem = path.file_stem()?.to_str()?.to_owned();
        (path.extension()? == "svg").then_some((stem, path))
    }));
    files.sort();
    let read = |path: &Path| {
        fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let mut files: Vec<(String, String)> = files
        .into_iter()
        .map(|(name, path)| (name, read(&path)))
        .collect();
    // What Carbon doesn't have as one icon is put together from its own.
    let carbon = |name: &str| {
        let found = files.iter().find(|(n, _)| n == name);
        found.unwrap_or_else(|| panic!("no icon {name}")).1.clone()
    };
    let diagonal =
        |name| carbon(name).replacen("<path ", "<path transform=\"rotate(-45 16 16)\" ", 1);
    // Someone in a seat, without the plus beside them.
    let passenger = carbon("passenger--plus");
    let plus = passenger.find("<path d=\"M30 6").expect("the plus");
    let after = plus + passenger[plus..].find("/>").expect("its end") + 2;
    let sitting = [&passenger[..plus], &passenger[after..]].concat();
    // Carbon's panel on the right, seen in a mirror.
    let mirrored =
        |name| carbon(name).replace("<path ", "<path transform=\"matrix(-1 0 0 1 32 0)\" ");
    // Carbon's angle without the little circle at its tip, which points up: from the front to
    // the middle of the round map.
    let angle = carbon("angle");
    let arms = angle.find("<path d=\"M9,24").expect("the angle's arms");
    let after = arms + angle[arms..].find("/>").expect("their end") + 2;
    let angle = [
        &angle[..arms],
        "<g transform=\"rotate(120 16 16) translate(.3 -3)\">\
         <path d=\"M17.65 5.56 15.92 4.56 3.53 26H28V24H7.05Z\"/>",
        &angle[after..].replace("</svg>", "</g></svg>"),
    ]
    .concat();
    // Only its two arrows: the small circle between them is drawn on the line it's on.
    let scroll = carbon("auto-scroll");
    let ring = scroll.find("<path d=\"M12,16").expect("the circle");
    let after = ring + scroll[ring..].find("/>").expect("its end") + 2;
    let ends = [&scroll[..ring], &scroll[after..]].concat();
    let arrows =
        carbon("arrows--horizontal").replace("<path ", "<path transform=\"rotate(-45 16 16)\" ");
    let made = [
        ("arrows--diagonal", arrows),
        ("angle-plain", angle),
        ("auto-scroll--ends", ends),
        ("sitting", sitting),
        ("diagonal-line--solid", diagonal("horizontal-line--solid")),
        ("left-panel--close", mirrored("right-panel--close")),
        ("left-panel--open", mirrored("right-panel--open")),
    ];
    files.extend(made.map(|(name, svg)| (name.to_owned(), svg)));
    let mut variants = String::new();
    let mut names = String::new();
    let mut svgs = String::new();
    for (name, svg) in &files {
        let ident = to_ident(name);
        // Paint everything white; the app tints it. Carbon SVGs have no fill.
        let svg = svg.replacen("<svg ", "<svg fill=\"#ffffff\" ", 1);
        writeln!(variants, "    {ident},").unwrap();
        writeln!(names, "            Icon::{ident} => {name:?},").unwrap();
        writeln!(svgs, "            Icon::{ident} => {svg:?},").unwrap();
    }

    let code = format!(
        "/// Every icon the UI can draw: IBM Carbon's, in `assets/icons/carbon/`.\n\
         #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\n\
         #[allow(dead_code, reason = \"not every icon is drawn in every build\")]\n\
         pub enum Icon {{\n{variants}}}\n\n\
         impl Icon {{\n\
         \x20   /// File name without `.svg`.\n\
         \x20   pub const fn name(self) -> &'static str {{\n        match self {{\n{names}        }}\n    }}\n\n\
         \x20   /// The SVG, recoloured white for tinting.\n\
         \x20   pub const fn svg(self) -> &'static str {{\n        match self {{\n{svgs}        }}\n    }}\n\
         }}\n"
    );
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("icons.rs"),
        code,
    )
    .unwrap();
}

/// `chevron--down` → `ChevronDown`, `cursor--1` → `Cursor1`, `3D-software` → `Software3D`,
/// `TXT` → `Txt`.
fn to_ident(name: &str) -> String {
    let mut parts: Vec<&str> = name.split(['-', '_']).filter(|p| !p.is_empty()).collect();
    // No name in Rust starts with a digit.
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        parts.rotate_left(1);
    }
    parts
        .into_iter()
        .map(|p| {
            // An acronym is written as a word.
            let is_word = p.len() > 1 && p.chars().all(|c| c.is_ascii_uppercase());
            let p = if is_word {
                p.to_ascii_lowercase()
            } else {
                p.to_owned()
            };
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// English (United States), the language of the version info's strings.
const LANGUAGE_EN_US: u16 = 0x0409;

fn embed_windows_resources(manifest_dir: &Path, assets: &Path) {
    let manifest = manifest_dir.join("ophanim.manifest");
    let ico = assets.join("icon/ophanim.ico");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rerun-if-changed={}", ico.display());
    // Resources are compiled with rc.exe on Windows, and MinGW's windres elsewhere.
    let is = |key: &str, value: &str| env::var(key).is_ok_and(|v| v == value);
    let can = cfg!(windows) || is("CARGO_CFG_TARGET_ENV", "gnu");
    if !is("CARGO_CFG_TARGET_OS", "windows") || !can {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    // FileVersion and ProductVersion come from the package version by default.
    res.set_icon(ico.to_str().unwrap())
        .set_manifest_file(manifest.to_str().unwrap())
        .set_language(LANGUAGE_EN_US)
        .set("FileDescription", "Ophanim")
        .set("ProductName", "Ophanim")
        .set("InternalName", "ophanim")
        .set("OriginalFilename", "ophanim.exe")
        .set(
            "LegalCopyright",
            "Copyright (C) 2026 Heracles Papatheodorou. GNU GPL v3.",
        );
    res.compile().expect("embedding Windows resources");
}
