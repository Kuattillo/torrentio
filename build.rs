fn main() {
    // Icono y metadatos del ejecutable de Windows.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/icon/torrentio.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/torrentio.ico");
        res.set("ProductName", "Torrentio");
        res.set("FileDescription", "Cliente de escritorio para qBittorrent");
        res.set("LegalCopyright", "MIT");
        res.set("OriginalFilename", "Torrentio.exe");
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        res.set("FileVersion", env!("CARGO_PKG_VERSION"));
        if let Err(e) = res.compile() {
            println!("cargo:warning=no se pudo incrustar el icono: {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icons");
}
