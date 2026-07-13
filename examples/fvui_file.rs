use std::error::Error;

use fvision::prelude::*;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/profile.fvui");
    let prepared = fvision::declarative::fvui::prepare_fvui_file(path)?;
    let mut app = Application::new("file-loaded .fvui", Rect::new(0, 0, 72, 20));
    let mounted = prepared.mount(app.root_mut());
    let profile = mounted.component("profile").expect("root component exists");
    println!(
        "mounted name: {:?}",
        mounted.read_property(profile, "name")?
    );
    Ok(())
}
