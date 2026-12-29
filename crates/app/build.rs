//! The icon and the version of the program file on Windows.

fn main() {
    println!("cargo::rerun-if-changed=icons/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("icons/icon.ico")
        .set("ProductName", "DragonBridge")
        .set("FileDescription", "DragonBridge")
        .compile()
        .expect("the resources of the program file");
}
