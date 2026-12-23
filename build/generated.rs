//! The source files the build generates, shared by the desktop app's build script
//! (`build.rs`) and the Android core's (`mobile/rust/build.rs`). `root` is the repository.

// The Last.fm API key and secret, from YTM_LASTFM_API_KEY and YTM_LASTFM_API_SECRET
// (GitHub secrets in release builds). They're XORed with random bytes made for this
// build, so neither is a plain string in the binary; src/lastfm.rs unmasks them. A
// build without them gets `None`, and Last.fm is off.
pub fn lastfm_key() {
    use std::hash::{BuildHasher, RandomState};
    println!("cargo:rerun-if-env-changed=YTM_LASTFM_API_KEY");
    println!("cargo:rerun-if-env-changed=YTM_LASTFM_API_SECRET");
    let var = |name| std::env::var(name).map(|v| v.trim().to_owned()).unwrap_or_default();
    let (key, secret) = (var("YTM_LASTFM_API_KEY"), var("YTM_LASTFM_API_SECRET"));
    let out = if key.is_empty() || secret.is_empty() {
        "None".to_owned()
    } else {
        // RandomState is seeded from the OS, so each build has its own pad.
        let seed = RandomState::new();
        let plain = format!("{key}\n{secret}").into_bytes();
        let pad: Vec<u8> = (0..plain.len()).map(|i| seed.hash_one(i) as u8).collect();
        let masked: Vec<u8> = plain.iter().zip(&pad).map(|(a, b)| a ^ b).collect();
        format!("Some((&{masked:?}, &{pad:?}))")
    };
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("lastfm_key.rs"), out).unwrap();
}

// Embed every theme (assets/themes/presets/<id>.json) as a table of id and text.
pub fn theme_presets(root: &std::path::Path) {
    let dir = root.join("assets/themes/presets");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut entries: Vec<_> = std::fs::read_dir(&dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    entries.sort();
    let mut out = String::from("&[\n");
    for p in entries {
        println!("cargo:rerun-if-changed={}", p.display());
        let id = p.file_stem().unwrap().to_string_lossy();
        out += &format!("    ({id:?}, include_str!({:?})),\n", p.display().to_string());
    }
    out += "]\n";
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("theme_presets.rs"), out).unwrap();
}

// Embed every theme preset's cover thumbnail (assets/themes/covers/<id>.jpg) as a
// table the settings page looks up by preset id.
pub fn theme_covers(root: &std::path::Path) {
    let dir = root.join("assets/themes/covers");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut entries: Vec<_> = std::fs::read_dir(&dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jpg")).collect())
        .unwrap_or_default();
    entries.sort();
    let mut out = String::from("&[\n");
    for p in entries {
        let id = p.file_stem().unwrap().to_string_lossy();
        out += &format!("    ({id:?}, include_bytes!({:?}).as_slice()),\n", p.display().to_string());
    }
    out += "]\n";
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("theme_covers.rs"), out).unwrap();
}

// `text` deflated into a file of the build's, for a table to `include_bytes!`; its path.
// What a run reads little of (a language it doesn't show) stays small in the binary and
// costs nothing until it's read (`src/packed.rs`).
fn pack(name: &str, text: &[u8]) -> String {
    use std::io::Write;
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(text).unwrap();
    let path = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join(format!("{name}.z"));
    std::fs::write(&path, z.finish().unwrap()).unwrap();
    path.display().to_string()
}

// The bundled text fonts (assets/fonts), packed, for the phone's core (`font_file!` in
// src/theme.rs).
#[allow(dead_code)]
pub fn fonts(root: &std::path::Path) {
    let dir = root.join("assets/fonts");
    println!("cargo:rerun-if-changed={}", dir.display());
    for p in std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ttf")) {
        pack(&format!("font-{}", p.file_stem().unwrap().to_string_lossy()), &std::fs::read(&p).unwrap());
    }
}

// Embed the player-script solver (assets/ejs), packed: about 150 KB of JavaScript that a
// run reads only when a signed-in stream needs solving.
pub fn solver(root: &std::path::Path) {
    for (name, file) in [("solver-lib", "yt.solver.lib.min.js"), ("solver-core", "yt.solver.core.min.js")] {
        let path = root.join("assets/ejs").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        pack(name, &std::fs::read(path).unwrap());
    }
}

// Embed every language's files (locales/<lang>/*.ftl), packed, as a table of language, its
// own name for itself (the pickers list every one) and its texts, one file after another.
// src/i18n.rs reads only the ones a run shows. `root` is the repository.
pub fn locales(root: &std::path::Path) {
    let dir = root.join("locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut langs: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    langs.sort();
    let mut out = String::from("&[\n");
    for lang in langs {
        println!("cargo:rerun-if-changed={}", lang.display());
        let mut files: Vec<_> = std::fs::read_dir(&lang).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ftl")).collect();
        files.sort();
        let mut text = String::new();
        for p in files {
            println!("cargo:rerun-if-changed={}", p.display());
            text += &std::fs::read_to_string(&p).unwrap();
            // A file without a last line break would run into the next one's first message.
            text.push('\n');
        }
        let id = lang.file_name().unwrap().to_string_lossy();
        let name = text.lines().find_map(|line| line.strip_prefix("language-name =")).map_or("", str::trim);
        out += &format!("    ({id:?}, {name:?}, include_bytes!({:?}).as_slice()),\n", pack(&format!("locale-{id}"), text.as_bytes()));
    }
    out += "]\n";
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("locales.rs"), out).unwrap();
}
