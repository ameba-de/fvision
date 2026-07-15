fn main() {
    fvision_build::CompilerConfiguration::new()
        .named_entry("ui/main.fvui", "generated_ui")
        .compile()
        .expect("example .fvui compiles");
}
