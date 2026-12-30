//! The icon and the version of the program file on Windows.

fn main() {
    println!("cargo::rerun-if-changed=icons/icon.ico");
    #[cfg(windows)]
    if let Err(e) = winresource::WindowsResource::new()
        .set_icon("icons/icon.ico")
        .set("ProductName", "CabBridge")
        .set("FileDescription", "CabBridge")
        .compile()
    {
        println!("cargo::error=The resources of the program file: {e}");
    }
}
