fn main() {
    println!("cargo:rerun-if-changed=res/app-icon.ico");
    // Read by `VERSION` in main.rs.
    println!("cargo:rerun-if-env-changed=DDLC_BUILD_VERSION");

    // Embed the application icon (and version info) into the Windows executable.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("res/app-icon.ico");
        // Runs as whoever starts it; elevation is asked for only where a folder needs it.
        res.set_manifest(
            r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
</assembly>"#,
        );
        res.set("CompanyName", "Gabriele Mantovani");
        res.set("LegalCopyright", "Copyright (c) 2026 Gabriele Mantovani");
        res.set("ProductName", "AfterDesk");
        res.set("FileDescription", "AfterDesk");
        if let Err(e) = res.compile() {
            // Not fatal: the app works fine without an embedded icon.
            println!("cargo:warning=failed to embed Windows resources: {e}");
        }
    }
}
