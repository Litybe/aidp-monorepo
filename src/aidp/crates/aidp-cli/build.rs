fn main() {
    println!("cargo:rerun-if-changed=../../../assets/logo/aidp.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        #[cfg(windows)]
        winresource::WindowsResource::new()
            .set_icon("../../../assets/logo/aidp.ico")
            .compile()
            .unwrap();
    }
}
