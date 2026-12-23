// The same generated sources as the desktop app (themes, Last.fm key), from the repository.
#[path = "../../build/generated.rs"]
mod generated;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(ytm_mobile)");
    println!("cargo:rustc-cfg=ytm_mobile");
    let root = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    generated::theme_covers(&root);
    generated::theme_presets(&root);
    generated::lastfm_key();
    generated::locales(&root);
    generated::solver(&root);
    generated::fonts(&root);
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "android") {
        // Relocations packed as Android has read them since 6.0 (a tenth of their size), and
        // functions that come out the same kept once.
        println!("cargo:rustc-link-arg-cdylib=-Wl,--pack-dyn-relocs=android");
        println!("cargo:rustc-link-arg-cdylib=-Wl,--icf=all");
    }
}
