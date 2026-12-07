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
    println!("cargo:rerun-if-changed=../../locales");
}
