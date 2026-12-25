fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "Kervana")
        .set("FileDescription", "Kervana")
        .compile()
        .expect("add the icon to the exe");
}
