fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("app.ico");
        res.set("ProductName", "FloppaOS Dual Boot");
        res.set("FileDescription", "FloppaOS Dual Boot");
        // Tests run without the admin manifest, so `cargo test` can start them.
        if std::env::var_os("FLOPPA_NO_MANIFEST").is_none() {
            res.set_manifest(include_str!("app.manifest"));
        }
        res.compile().expect("resources");
    }
}
