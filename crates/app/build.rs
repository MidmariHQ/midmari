fn main() {
    println!("cargo:rerun-if-env-changed=SLINT_STYLE");
    // The menus that Slint draws take the style of the system. Slint picks a style at build time only.
    // Linux gets Fluent by name, because Slint's own choice there can need Qt.
    let style = std::env::var("SLINT_STYLE").unwrap_or_else(|_| {
        let system = std::env::var("CARGO_CFG_TARGET_OS").expect("Cargo names the system");
        if system == "macos" || system == "ios" {
            "cupertino"
        } else {
            "fluent"
        }
        .into()
    });
    println!("cargo:rustc-env=CONTROL_STYLE={style}");
    // The test of the screens finds its controls with the names in a debug build.
    let debug = std::env::var("PROFILE").is_ok_and(|p| p == "debug");
    let config = slint_build::CompilerConfiguration::new()
        .with_style(style)
        .with_bundled_translations("translations")
        .with_debug_info(debug);
    slint_build::compile_with_config("ui/main.slint", config).expect("the UI compiles");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "macos") {
        // The library for sounds names functions that came with macOS 14.2. An older macOS still opens the app.
        println!("cargo:rustc-link-arg-bins=-Wl,-weak_framework,CoreAudio");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        // Windows takes the icon, the name, and the version of an app from its file.
        println!("cargo:rerun-if-changed=../../assets/icon.ico");
        winresource::WindowsResource::new()
            .set_icon("../../assets/icon.ico")
            .set("ProductName", "Midmari")
            .set("FileDescription", "Midmari")
            .compile_for("midmari")
            .expect("the resources of Windows compile");
    }
}
