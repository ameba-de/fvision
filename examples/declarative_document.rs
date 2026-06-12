use std::io;

use fvision::prelude::*;

const PROFILE_DOCUMENT: &str = r#"
    component ProfileView {
        property string name = "Ada";
        property bool logs = false;

        window "Profile" {
            form "Details" {
                text name: "~N~ame";
                checkbox logs: "~L~ogs";
                default save: "~S~ave";
            }
        }
    }

    ui {
        component ProfileView {
            name: "Grace";
            logs: true;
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

fn main() -> io::Result<()> {
    let mut app = Application::new("declarative document demo", Rect::new(0, 0, 72, 20));
    let mut output = MemoryOutputDriver::new(Size::new(72, 20));

    app.push_ui_document_text(PROFILE_DOCUMENT)?;
    app.render_with_output(&mut output)?;

    if let Some(surface) = output.surface() {
        println!("{}", surface_to_text(surface));
    }

    Ok(())
}
