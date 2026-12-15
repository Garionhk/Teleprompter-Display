//! Gives the Windows program its icon and name.

fn main() {
    println!("cargo:rerun-if-changed=packaging/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("packaging/icon.ico")
            .set("ProductName", "Teleprompter")
            .set("FileDescription", "Teleprompter")
            .compile()
            .expect("could not add the Windows icon");
    }
}
