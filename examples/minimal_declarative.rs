use std::{collections::VecDeque, error::Error};

use fvision::prelude::*;

const HELLO_UI: &str = r#"
    fvui 1;
    component Hello {
        in-out property<string> name = "Ada";
        action submit(string name);

        Window shell {
            title: "Minimal declarative UI";
            Column body {
                gap: 1;
                Text prompt { text: "Name"; }
                TextInput name { value <=> self.name; }
                Button submit { text: "~O~K"; on activated: self.submit(self.name); }
            }
        }
    }
    ui {
        Hello hello {}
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
    let mut app = Application::new("minimal declarative fvision app", Rect::new(0, 0, 48, 12));
    let mut output = MemoryOutputDriver::new(Size::new(48, 12));

    let mut mounted = app.push_fvui_text(HELLO_UI)?;
    app.render_with_output(&mut output)?;

    if let Some(surface) = output.surface() {
        println!("{}", surface_to_text(surface));
    }
    let hello = mounted.component("hello").expect("root component exists");
    if let Some(command) = mounted.command_for_action(hello, "submit") {
        println!(
            "semantic action `submit` uses implementation command {:?}",
            command
        );
        let mut input = MemoryInputDriver::new(VecDeque::from(vec![Event::Command(command)]));
        app.run_command_loop_with_drivers(&mut input, &mut output, |app, command, _, _| {
            if let FvuiDispatchOutcome::Action(event) = mounted
                .dispatch_command(app.root_mut(), command)
                .map_err(std::io::Error::other)?
            {
                println!("action result: {:?}", event.arguments);
                return Ok(false);
            }
            Ok(true)
        })?;
    }
    println!("name: {:?}", mounted.read_property(hello, "name")?);

    Ok(())
}
