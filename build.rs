//! Donne au fichier .exe son icône et son nom dans Windows.
include!("src/icon.rs");

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("waves.ico");
    let frames: Vec<_> = [16usize, 32, 48, 256]
        .into_iter()
        .map(|n| image::codecs::ico::IcoFrame::as_png(&icon_rgba(n), n as u32, n as u32, image::ExtendedColorType::Rgba8).unwrap())
        .collect();
    image::codecs::ico::IcoEncoder::new(std::fs::File::create(&ico).unwrap()).encode_images(&frames).unwrap();
    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico.to_str().unwrap()).set("ProductName", "Waves").set("FileDescription", "Waves");
    if let Err(e) = res.compile() {
        println!("cargo:warning=icône non ajoutée : {e}");
    }
}
