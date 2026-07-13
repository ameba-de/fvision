use std::error::Error;

use fvision::prelude::*;

const PROFILE_DOCUMENT: &str = r#"
    fvui 1;
    component ProfileView {
        in property<string> name = "Ada";

        Window profile {
            title: "Profile";
            Column details {
                Text heading { text: "Portable .fvui document"; }
                Text name { text: self.name; }
            }
        }
    }

    ui {
        ProfileView profile {
            name: "Grace";
        }
    }
"#;

fn surface_to_text(surface: &Surface) -> String {
    let mut rendered = String::new();
    for (row_index, row) in surface.rows().enumerate() {
        if row_index > 0 {
            rendered.push('\n');
        }
        let line: String = row.iter().map(|cell| cell.symbol.as_str()).collect();
        rendered.push_str(line.trim_end());
    }
    rendered
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = Application::new("declarative document demo", Rect::new(0, 0, 72, 20));
    let mut output = MemoryOutputDriver::new(Size::new(72, 20));

    app.push_fvui_text(PROFILE_DOCUMENT)?;
    app.render_with_output(&mut output)?;

    if let Some(surface) = output.surface() {
        println!("{}", surface_to_text(surface));
    }

    Ok(())
}
