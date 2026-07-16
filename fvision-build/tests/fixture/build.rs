fn main() {
    let mut configuration = fvision_build::CompilerConfiguration::new();
    configuration
        .register_control(
            fvision_build::ControlSchema::custom("fixture.Badge", fvision_build::ChildRule::None)
                .property(
                    "text",
                    fvision_build::schema_property(
                        fvision_build::SchemaType::String,
                        Some(fvision_build::UiValue::String(String::new())),
                        fvision_build::UpdateImpact::MeasureArrange,
                    ),
                ),
        )
        .expect("fixture custom schema registers")
        .entry("ui/main.fvui")
        .entry("ui/typed-boundary.fvui")
        .entry("ui/other-screen.fvui")
        .entry("ui/default-order.fvui")
        .entry("ui/default-failure.fvui")
        .entry("ui/custom.fvui");
    configuration
        .compile()
        .expect("fixture .fvui files compile");
}
