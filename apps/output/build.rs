//! On Windows, puts the app's icon inside the output engine's program
//! (ADR-0017), so Task Manager and the taskbar show it.

fn main() {
    // Building for Windows only (it needs Windows' resource compiler).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=../../packaging/file-icons/app.ico");
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../packaging/file-icons/app.ico");
        // A broken icon must stop the build.
        #[allow(clippy::expect_used)]
        resource.compile().expect("the Windows icon compiles");
    }
}
