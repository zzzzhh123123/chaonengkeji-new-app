fn main() {
    slint_build::compile("ui/app.slint")
        .expect("Failed to compile the Slint user interface");

    // Embed the custom Windows executable icon.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/chaonengkeji.ico");
        winres::WindowsResource::new()
            .set_icon("assets/chaonengkeji.ico")
            .compile()
            .expect("Failed to embed the Windows application icon");
    }
}
