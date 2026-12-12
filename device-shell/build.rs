fn main() {
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-changed=i18n");
    let config = slint_build::CompilerConfiguration::new().with_bundled_translations("i18n");
    slint_build::compile_with_config("ui/app-window.slint", config)
        .expect("Slint UI did not compile");
}
