fn main() {
    // The interface tests find elements through debug information.
    let debug = std::env::var("PROFILE").is_ok_and(|p| p == "debug");
    let config = slint_build::CompilerConfiguration::new()
        .with_default_translation_context(slint_build::DefaultTranslationContext::None)
        .with_bundled_translations("lang")
        .with_debug_info(debug);
    slint_build::compile_with_config("ui/app.slint", config).expect("the interface compiles");
}
