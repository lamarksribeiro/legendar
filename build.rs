//! Gives the Windows program its icon and description. Nothing to do elsewhere.
fn main() {
    println!("cargo:rerun-if-changed=assets/icons/legendar.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/icons/legendar.ico")
        .set("ProductName", "Legendar")
        .set("FileDescription", "Legendar")
        .set("LegalCopyright", "Apache-2.0")
        .compile()
        .expect("resources");
}
