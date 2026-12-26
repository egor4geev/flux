fn main() {
    println!("cargo:rerun-if-changed=native/mac.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("native/mac.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("board_page");
        for framework in ["AppKit", "WebKit", "QuartzCore"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
