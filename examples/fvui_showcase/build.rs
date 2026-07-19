fn main() {
    fvision_build::CompilerConfiguration::new()
        .named_entry("ui/showcase.fvui", "showcase_ui")
        .compile()
        .expect("showcase .fvui compiles");
}
