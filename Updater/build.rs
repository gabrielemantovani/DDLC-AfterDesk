fn main() {
    // Embed version info into the Windows executable.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set("CompanyName", "Gabriele Mantovani");
        res.set("LegalCopyright", "Copyright (c) 2026 Gabriele Mantovani");
        res.set("ProductName", "AfterDesk");
        res.set("FileDescription", "AfterDesk Updater");
        if let Err(e) = res.compile() {
            println!("cargo:warning=failed to embed Windows resources: {e}");
        }
    }
}
