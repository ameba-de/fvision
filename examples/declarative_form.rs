use std::{collections::VecDeque, io};

use fvision::prelude::*;

const PROFILE_FORM: &str = r#"
    form "Profile" {
        id: 700;
        input_width: 16;
        fields {
            text name: "~N~ame" = "";
            text city: "~C~ity" = "";
            checkbox logs: "~L~ogs" = false;
            select theme: "~T~heme" = ["Light", "Dark", "System"];
        }
        actions {
            default save: "~S~ave";
            cancel cancel: "~C~ancel";
        }
    }
"#;

#[derive(Debug, PartialEq, Eq)]
struct Profile {
    name: String,
    city: String,
    logs: bool,
    theme: usize,
}

impl FormData for Profile {
    type Error = FormDataError;

    fn to_form_state(&self) -> FormState {
        let mut state = FormState::new();
        state.set("name", &self.name);
        state.set("city", &self.city);
        state.set_bool("logs", self.logs);
        state.set_usize("theme", self.theme);
        state
    }

    fn update_from_form_state(&mut self, state: &FormState) -> Result<(), Self::Error> {
        self.name = state
            .get("name")
            .ok_or_else(|| FormDataError::missing_key("name"))?
            .to_string();
        self.city = state
            .get("city")
            .ok_or_else(|| FormDataError::missing_key("city"))?
            .to_string();
        self.logs = state
            .get_bool("logs")
            .ok_or_else(|| FormDataError::missing_key("logs"))?;
        self.theme = state
            .get_usize("theme")
            .map_err(|err| FormDataError::invalid_value("theme", err))?
            .ok_or_else(|| FormDataError::missing_key("theme"))?;
        Ok(())
    }
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent {
        code,
        modifiers: Modifiers::default(),
    })
}

fn char_key(ch: char) -> Event {
    key(KeyCode::Char(ch))
}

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
    let mut profile = Profile {
        name: "Ada".to_string(),
        city: "Berlin".to_string(),
        logs: true,
        theme: 1,
    };
    let mut app = Application::new("declarative form demo", Rect::new(0, 0, 64, 18));

    let mut input = MemoryInputDriver::new(VecDeque::from(vec![
        char_key('G'),
        char_key('r'),
        char_key('a'),
        char_key('c'),
        char_key('e'),
        key(KeyCode::Enter),
    ]));
    let mut output = MemoryOutputDriver::new(Size::new(64, 18));

    let result =
        app.form_text_with_data_and_drivers(PROFILE_FORM, &mut profile, &mut input, &mut output)?;

    println!("Accepted: {}", result.accepted());
    println!("Action: {:?}", result.action_key());
    println!("Profile: {profile:?}");

    if let Some(surface) = output.surface() {
        println!();
        println!("{}", surface_to_text(surface));
    }

    Ok(())
}
