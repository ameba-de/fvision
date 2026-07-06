use std::{collections::VecDeque, io};

use fvision::prelude::*;

const HELLO_UI: &str = r#"
    ui {
        column {
            gap: 1;
            padding: 1;
            text "Minimal declarative UI";
            form "Hello" {
                id: 1;
                text name: "~N~ame" = "Ada";
                checkbox logs: "~L~ogs";
                default ok: "~O~K";
            }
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
    let mut app = Application::new("minimal declarative fvision app", Rect::new(0, 0, 48, 12));
    let mut output = MemoryOutputDriver::new(Size::new(48, 12));

    let mounted = app.push_tracked_ui(UiSource::text(HELLO_UI))?;
    app.render_with_output(&mut output)?;

    if let Some(surface) = output.surface() {
        println!("{}", surface_to_text(surface));
    }
    if let Some(ok) = mounted.action("ok") {
        println!(
            "semantic action `{}` uses command {:?}",
            ok.key(),
            ok.command()
        );
        let mut input = MemoryInputDriver::new(VecDeque::from(vec![Event::Command(ok.command())]));
        let mut submitted_state = FormState::new();
        app.run_command_loop_with_drivers(&mut input, &mut output, |app, command, _, _| {
            if let Some(result) = mounted.action_result_for_command(command, app.root()) {
                if result.is("ok") {
                    result.apply_to_state(&mut submitted_state);
                }
                println!(
                    "action result: {} {:?}",
                    result.action_key(),
                    submitted_state.values()
                );
                return Ok(false);
            }
            Ok(true)
        })?;
    }
    println!("state: {:?}", mounted.read_state(app.root()).values());

    Ok(())
}
