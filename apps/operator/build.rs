//! Compiles the Slint UI (`ui/app.slint`) into Rust at build time.

fn main() {
    // Build scripts may panic: a broken UI file must stop the build, and
    // the panic message shows the Slint compiler's error.
    #[allow(clippy::expect_used)]
    slint_build::compile("ui/app.slint").expect("the Slint UI compiles");
}
