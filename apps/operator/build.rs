//! Compiles the Slint UI (`ui/app.slint`) into Rust at build time, and on
//! Windows puts the app's icon inside the program (ADR-0017).

fn main() {
    // The UI tests find controls by name, which needs Slint's debug info.
    // Released programs go without it.
    let debug_build = std::env::var("PROFILE").as_deref() == Ok("debug");
    let configuration = slint_build::CompilerConfiguration::new().with_debug_info(debug_build);
    // Build scripts may panic: a broken UI file must stop the build, and
    // the panic message shows the Slint compiler's error.
    #[allow(clippy::expect_used)]
    slint_build::compile_with_config("ui/app.slint", configuration).expect("the Slint UI compiles");

    // The icon Explorer, the Start menu and the taskbar show for the
    // program. Building for Windows only (it needs Windows' resource
    // compiler).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=../../packaging/file-icons/app.ico");
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../packaging/file-icons/app.ico");
        #[allow(clippy::expect_used)]
        resource.compile().expect("the Windows icon compiles");
    }
}
