use std::error::Error;

use fvision::prelude::*;

fvision::include_fvui!();

fn main() -> Result<(), Box<dyn Error>> {
    let mut application =
        Application::new("build-generated .fvui example", Rect::new(0, 0, 72, 20));
    let mut builder = generated_ui::Ui::builder();
    builder
        .example()
        .message("Typed at Rust compile time".into());
    let ui = builder.mount(&mut application)?;
    println!(
        "mounted {} generated component(s): {}",
        ui.as_mounted().root_instances().len(),
        ui.example().message()
    );
    Ok(())
}
