use std::error::Error;

use fvision::prelude::*;

fvision::include_fvui!();

fn main() -> Result<(), Box<dyn Error>> {
    let mut application =
        Application::new("build-generated .fvui example", Rect::new(0, 0, 72, 20));
    let mounted = generated_ui::mount(&mut application)?;
    println!(
        "mounted {} generated component(s)",
        mounted.root_instances().len()
    );
    Ok(())
}
