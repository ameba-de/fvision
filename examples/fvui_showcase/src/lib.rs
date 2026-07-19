use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use fvision::{
    declarative::fvui::{
        ControlRegistry, Diagnostic, DiagnosticSeverity, MemorySourceResolver, NormalizedDocument,
        NormalizedNode, SourceTable, analyze, compile,
    },
    prelude::*,
};

fvision::include_fvui!();

const INITIAL_WIDTH: u16 = 100;
const INITIAL_HEIGHT: u16 = 32;
const SOURCE_EDITOR_WINDOW_ID: WidgetId = WidgetId::new(900_000);
const SOURCE_EDITOR_ID: WidgetId = WidgetId::new(900_001);

const VALID_SAMPLE: &str = r#"fvui 1;

component Greeting {
    in-out property<string> name = "World";
    action greeted(string name);

    Dialog shell {
        title: "Greeting";
        Column body {
            gap: 1;
            Text message { text: format("Hello, {}!", self.name); }
            TextInput name { value <=> self.name; }
            Button greet {
                text: "~G~reet";
                on activated: self.greeted(self.name);
            }
        }
    }
}

ui { Greeting greeting {} }
"#;

const BROKEN_SAMPLE: &str = r#"fvui 1;

component Broken {
    in property<string> title = "Broken example";

    Dialog shell {
        title: self.title;
        MissingControl missing {}
    }
}

ui { Broken broken {} }
"#;

const INITIAL_RESULT: &str = "Ready: edit the source or load the broken sample.";

#[derive(Debug, Clone, PartialEq, Eq)]
enum HostRequest {
    Validate,
    EditFile,
    LoadSample(String),
    SelectTheme(String),
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InspectionResult {
    status: String,
    summary: String,
    rows: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default)]
struct FvuiSyntaxHighlighter;

impl SyntaxHighlighter for FvuiSyntaxHighlighter {
    fn tokenize_line(
        &self,
        line: &str,
        line_index: usize,
        start_state: &SyntaxState,
    ) -> SyntaxLineTokens {
        let mut tokens = RustLikeSyntaxHighlighter.tokenize_line(line, line_index, start_state);
        let chars = line.chars().collect::<Vec<_>>();
        let mut start = 0;

        while start < chars.len() {
            if chars[start] != '_' && !chars[start].is_ascii_alphabetic() {
                start += 1;
                continue;
            }
            let mut end = start + 1;
            while end < chars.len() && (chars[end] == '_' || chars[end].is_ascii_alphanumeric()) {
                end += 1;
            }
            let word = chars[start..end].iter().collect::<String>();
            let overlaps_existing = tokens
                .spans
                .iter()
                .any(|span| span.start < end && start < span.end);
            if !overlaps_existing && is_fvui_keyword(&word) {
                tokens.spans.push(
                    SyntaxTokenSpan::new(start, end)
                        .scope(format!("fvui.keyword.{word}"))
                        .role(SyntaxRole::Keyword)
                        .accent(SyntaxAccent::Purple),
                );
            } else if !overlaps_existing && is_fvui_primitive(&word) {
                tokens.spans.push(
                    SyntaxTokenSpan::new(start, end)
                        .scope(format!("fvui.type.{word}"))
                        .role(SyntaxRole::TypeName)
                        .accent(SyntaxAccent::Cyan),
                );
            }
            start = end;
        }

        tokens.spans.sort_by_key(|span| (span.start, span.end));
        tokens
    }
}

fn is_fvui_keyword(word: &str) -> bool {
    matches!(
        word,
        "fvui"
            | "record"
            | "component"
            | "property"
            | "action"
            | "ui"
            | "in"
            | "out"
            | "private"
            | "when"
            | "on"
            | "self"
            | "true"
            | "false"
    )
}

fn is_fvui_primitive(word: &str) -> bool {
    matches!(word, "bool" | "float" | "int" | "model" | "string")
}

fn count_control_nodes(nodes: &[NormalizedNode]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            NormalizedNode::Control(control) => 1 + count_control_nodes(&control.children),
            NormalizedNode::Component(component) => {
                count_control_nodes(&component.projected_children)
            }
            NormalizedNode::Conditional(conditional) => {
                count_control_nodes(&conditional.when_true)
                    + count_control_nodes(&conditional.when_false)
            }
            NormalizedNode::ChildrenSlot(_) => 0,
        })
        .sum()
}

fn document_summary(document: &NormalizedDocument) -> String {
    let components = document.components.len();
    let controls = document
        .components
        .iter()
        .map(|component| count_control_nodes(&component.nodes))
        .sum::<usize>()
        + count_control_nodes(&document.root);
    let properties = document
        .components
        .iter()
        .map(|component| component.properties.len())
        .sum::<usize>();
    let actions = document
        .components
        .iter()
        .map(|component| component.actions.len())
        .sum::<usize>();
    format!(
        "FVUI {}: {components} component(s), {controls} control(s), {properties} property/properties, {actions} action(s).",
        document.version
    )
}

fn format_diagnostic(index: usize, diagnostic: &Diagnostic, sources: &SourceTable) -> Vec<String> {
    let Some(source) = sources.get(diagnostic.primary.source()) else {
        return vec![
            format!("{}. unknown source", index + 1),
            format!("   [{}]", diagnostic.category),
            format!("   {}", diagnostic.message),
        ];
    };
    let (start, _) = source.span_locations(diagnostic.primary);
    let severity = match diagnostic.severity {
        DiagnosticSeverity::Error => "ERROR",
        DiagnosticSeverity::Warning => "WARNING",
    };
    vec![
        format!(
            "{}. {}:{}:{}",
            index + 1,
            source.name(),
            start.line,
            start.column
        ),
        format!("   {severity} [{}]", diagnostic.category),
        format!("   {}", diagnostic.message),
    ]
}

fn inspect_source(source: &str) -> InspectionResult {
    let frontend = compile("inspector.fvui", source, &MemorySourceResolver::new());
    let analysis = analyze(&frontend, &ControlRegistry::standard());

    if let Some(document) = analysis.document.as_ref() {
        let summary = document_summary(document);
        return InspectionResult {
            status: "Validation passed: the document is ready to mount.".into(),
            summary: summary.clone(),
            rows: vec!["OK: document is valid".into(), summary],
        };
    }

    let error_count = analysis
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
        .count();
    let warning_count = analysis.diagnostics.len().saturating_sub(error_count);
    let rows = analysis
        .diagnostics
        .iter()
        .enumerate()
        .flat_map(|(index, diagnostic)| format_diagnostic(index, diagnostic, &frontend.sources))
        .collect::<Vec<_>>();
    InspectionResult {
        status: format!("Validation found {error_count} error(s) and {warning_count} warning(s)."),
        summary: "Fix the listed diagnostics, then validate the source again.".into(),
        rows: if rows.is_empty() {
            vec!["Validation failed without a structured diagnostic.".into()]
        } else {
            rows
        },
    }
}

fn theme_for_name(name: &str) -> Option<(&'static str, Theme)> {
    match name {
        "classic" => Some(("Classic", Theme::classic())),
        "monochrome" => Some(("Monochrome", Theme::monochrome())),
        "dark" => Some(("Dark", Theme::dark())),
        _ => None,
    }
}

fn diagnostic_rows(
    rows: impl IntoIterator<Item = String>,
) -> Vec<showcase_ui::ModelRow<showcase_ui::DiagnosticEntry>> {
    rows.into_iter()
        .enumerate()
        .map(|(index, text)| {
            showcase_ui::ModelRow::new(showcase_ui::DiagnosticEntry { text })
                .with_key(format!("diagnostic-{index}"))
        })
        .collect()
}

fn install_callbacks(
    ui: &mut showcase_ui::Ui,
    requests: Rc<RefCell<VecDeque<HostRequest>>>,
) -> Result<(), FvuiError> {
    let validate_requests = Rc::clone(&requests);
    ui.showcase_mut().on_validate(move || {
        validate_requests
            .borrow_mut()
            .push_back(HostRequest::Validate)
    })?;

    let edit_requests = Rc::clone(&requests);
    ui.showcase_mut()
        .on_edit_file(move || edit_requests.borrow_mut().push_back(HostRequest::EditFile))?;

    let sample_requests = Rc::clone(&requests);
    ui.showcase_mut().on_load_sample(move |kind| {
        sample_requests
            .borrow_mut()
            .push_back(HostRequest::LoadSample(kind));
    })?;

    let theme_requests = Rc::clone(&requests);
    ui.showcase_mut().on_select_theme(move |name| {
        theme_requests
            .borrow_mut()
            .push_back(HostRequest::SelectTheme(name));
    })?;

    ui.showcase_mut()
        .on_quit(move || requests.borrow_mut().push_back(HostRequest::Quit))?;
    Ok(())
}

fn apply_theme(
    app: &mut Application,
    ui: &mut showcase_ui::Ui,
    name: &str,
) -> Result<bool, FvuiError> {
    let Some((display_name, theme)) = theme_for_name(name) else {
        return Ok(false);
    };
    app.set_theme(theme);
    ui.showcase_mut().set_theme_name(app, display_name.into())?;
    Ok(true)
}

fn apply_inspection(
    app: &mut Application,
    ui: &mut showcase_ui::Ui,
    diagnostics: showcase_ui::ModelHandle<showcase_ui::DiagnosticEntry>,
    result: InspectionResult,
) -> Result<(), FvuiError> {
    ui.showcase_mut().set_status(app, result.status)?;
    ui.showcase_mut().set_summary(app, result.summary)?;
    ui.showcase_mut().set_selected(app, 0)?;
    ui.list_model_mut(app, diagnostics)?
        .reset(diagnostic_rows(result.rows))?;
    Ok(())
}

fn load_sample(
    app: &mut Application,
    ui: &mut showcase_ui::Ui,
    diagnostics: showcase_ui::ModelHandle<showcase_ui::DiagnosticEntry>,
    kind: &str,
) -> Result<bool, FvuiError> {
    let (source, label) = match kind {
        "valid" => (VALID_SAMPLE, "valid example"),
        "broken" => (BROKEN_SAMPLE, "broken example"),
        _ => return Ok(false),
    };
    ui.showcase_mut().set_source(app, source.into())?;
    let _ = app
        .root_mut()
        .set_input_line_text_value(SOURCE_EDITOR_ID, source);
    ui.showcase_mut().set_status(
        app,
        format!("Loaded the {label}; choose Validate to inspect it."),
    )?;
    ui.showcase_mut()
        .set_summary(app, "No validation has run for this source yet.".into())?;
    ui.showcase_mut().set_selected(app, 0)?;
    ui.list_model_mut(app, diagnostics)?
        .reset(diagnostic_rows([format!("Ready: {label} loaded")]))?;
    Ok(true)
}

fn current_source(app: &Application, embedded_source: WidgetId) -> String {
    app.root()
        .input_line_text_value(SOURCE_EDITOR_ID)
        .or_else(|| app.root().input_line_text_value(embedded_source))
        .unwrap_or_default()
}

fn open_source_editor(app: &mut Application, source: &str) -> bool {
    if app.root().input_line_text_value(SOURCE_EDITOR_ID).is_some() {
        return app
            .root_mut()
            .activate_top_level_window(SOURCE_EDITOR_WINDOW_ID);
    }

    let editor = EditWindow::new(
        SOURCE_EDITOR_WINDOW_ID,
        "FVUI Source Editor - F6 returns",
        source,
    )
    .with_width_policy(
        AxisSizePolicy::new(AxisSizeTarget::Percent(78))
            .with_minimum(52)
            .with_maximum(120),
    )
    .with_height_policy(
        AxisSizePolicy::new(AxisSizeTarget::Percent(72))
            .with_minimum(16)
            .with_maximum(38),
    )
    .with_viewport_margin(LayoutInsets::all(1))
    .with_syntax_highlighter(FvuiSyntaxHighlighter)
    .with_number(1);
    app.root_mut().push_child(editor);
    app.root_mut()
        .activate_top_level_window(SOURCE_EDITOR_WINDOW_ID)
}

pub fn run() -> std::io::Result<()> {
    let mut app = Application::new(
        "FVision .fvui Inspector",
        Rect::new(0, 0, INITIAL_WIDTH, INITIAL_HEIGHT),
    );
    app.set_theme(Theme::dark());

    let mut builder = showcase_ui::Ui::builder();
    let diagnostics = builder
        .showcase()
        .diagnostics_model(showcase_ui::Model::list(diagnostic_rows([
            INITIAL_RESULT.into()
        ])));
    let mut ui = builder.mount(&mut app).map_err(std::io::Error::other)?;
    ui.showcase_mut()
        .set_source(&mut app, VALID_SAMPLE.into())
        .map_err(std::io::Error::other)?;
    let source_widget = ui
        .as_mounted()
        .widget("showcase.source")
        .expect("generated source editor exists");
    let requests = Rc::new(RefCell::new(VecDeque::new()));
    install_callbacks(&mut ui, Rc::clone(&requests)).map_err(std::io::Error::other)?;

    app.run_command_loop(move |app, command, _, _| {
        let outcome = ui
            .dispatch_command(app, command)
            .map_err(std::io::Error::other)?;
        if outcome == showcase_ui::DispatchOutcome::Unhandled {
            return Ok(!matches!(command, CommandId::QUIT | CommandId::CANCEL));
        }

        while let Some(request) = requests.borrow_mut().pop_front() {
            match request {
                HostRequest::Validate => {
                    let source = current_source(app, source_widget);
                    apply_inspection(app, &mut ui, diagnostics, inspect_source(&source))
                        .map_err(std::io::Error::other)?;
                }
                HostRequest::EditFile => {
                    let source = current_source(app, source_widget);
                    let _ = open_source_editor(app, &source);
                    ui.showcase_mut()
                        .set_status(
                            app,
                            "Editing in a syntax-highlighted window; F6 returns and Validate reads that buffer."
                                .into(),
                        )
                        .map_err(std::io::Error::other)?;
                }
                HostRequest::LoadSample(kind) => {
                    load_sample(app, &mut ui, diagnostics, &kind).map_err(std::io::Error::other)?;
                }
                HostRequest::SelectTheme(name) => {
                    apply_theme(app, &mut ui, &name).map_err(std::io::Error::other)?;
                }
                HostRequest::Quit => return Ok(false),
            }
        }
        Ok(true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mounted_ui() -> (
        Application,
        showcase_ui::Ui,
        showcase_ui::ModelHandle<showcase_ui::DiagnosticEntry>,
    ) {
        let mut app = Application::new("test", Rect::new(0, 0, 80, 25));
        let mut builder = showcase_ui::Ui::builder();
        let diagnostics = builder
            .showcase()
            .diagnostics_model(showcase_ui::Model::list(diagnostic_rows(Vec::new())));
        let mut ui = builder.mount(&mut app).unwrap();
        ui.showcase_mut()
            .set_source(&mut app, VALID_SAMPLE.into())
            .unwrap();
        (app, ui, diagnostics)
    }

    #[test]
    fn theme_names_resolve_to_the_expected_runtime_modes() {
        assert_eq!(
            theme_for_name("classic").unwrap().1.mode,
            ThemeMode::Classic
        );
        assert_eq!(
            theme_for_name("monochrome").unwrap().1.mode,
            ThemeMode::Monochrome
        );
        assert_eq!(theme_for_name("dark").unwrap().1.mode, ThemeMode::Dark);
        assert!(theme_for_name("unknown").is_none());
    }

    #[test]
    fn valid_sample_is_checked_by_the_real_frontend() {
        let result = inspect_source(VALID_SAMPLE);
        assert_eq!(
            result.status,
            "Validation passed: the document is ready to mount."
        );
        assert!(result.summary.contains("1 component(s)"));
        assert!(result.summary.contains("5 control(s)"));
        assert_eq!(result.rows[0], "OK: document is valid");
    }

    #[test]
    fn broken_sample_reports_a_structured_source_diagnostic() {
        let result = inspect_source(BROKEN_SAMPLE);
        assert!(result.status.contains("1 error(s)"));
        assert!(
            result
                .rows
                .iter()
                .any(|row| row.contains("inspector.fvui:8:9"))
        );
        assert!(
            result
                .rows
                .iter()
                .any(|row| row.contains("ERROR [unknown-control]"))
        );
        assert!(result.rows.iter().any(|row| row.contains("MissingControl")));
    }

    #[test]
    fn generated_showcase_mounts_a_dialog_shell() {
        let (_, ui, _) = mounted_ui();
        assert!(
            ui.as_mounted()
                .document()
                .print()
                .contains("control Dialog key=shell")
        );
    }

    #[test]
    fn generated_ui_switches_all_runtime_themes_through_typed_state() {
        let (mut app, mut ui, _) = mounted_ui();
        for (name, display_name, mode) in [
            ("classic", "Classic", ThemeMode::Classic),
            ("monochrome", "Monochrome", ThemeMode::Monochrome),
            ("dark", "Dark", ThemeMode::Dark),
        ] {
            assert!(apply_theme(&mut app, &mut ui, name).unwrap());
            assert_eq!(app.root().theme().mode, mode);
            assert_eq!(ui.showcase().theme_name(), display_name);
        }
        assert!(!apply_theme(&mut app, &mut ui, "unknown").unwrap());
    }

    #[test]
    fn generated_ui_routes_typed_inspector_actions() {
        let (mut app, mut ui, _) = mounted_ui();
        let requests = Rc::new(RefCell::new(VecDeque::new()));
        install_callbacks(&mut ui, Rc::clone(&requests)).unwrap();

        let validate = ui.as_mounted().widget("showcase.validate").unwrap();
        let command = ui
            .as_mounted()
            .command_for_control_event(validate, "activated")
            .unwrap();
        assert!(matches!(
            ui.dispatch_command(&mut app, command).unwrap(),
            showcase_ui::DispatchOutcome::Action(showcase_ui::Action::ShowcaseValidate)
        ));
        assert_eq!(
            requests.borrow_mut().pop_front(),
            Some(HostRequest::Validate)
        );

        let edit_file = ui.as_mounted().widget("showcase.edit_file").unwrap();
        let command = ui
            .as_mounted()
            .command_for_control_event(edit_file, "activated")
            .unwrap();
        assert!(matches!(
            ui.dispatch_command(&mut app, command).unwrap(),
            showcase_ui::DispatchOutcome::Action(showcase_ui::Action::ShowcaseEditFile)
        ));
        assert_eq!(
            requests.borrow_mut().pop_front(),
            Some(HostRequest::EditFile)
        );

        let broken = ui.as_mounted().widget("showcase.broken").unwrap();
        let command = ui
            .as_mounted()
            .command_for_control_event(broken, "activated")
            .unwrap();
        assert!(matches!(
            ui.dispatch_command(&mut app, command).unwrap(),
            showcase_ui::DispatchOutcome::Action(showcase_ui::Action::ShowcaseLoadSample { .. })
        ));
        assert_eq!(
            requests.borrow_mut().pop_front(),
            Some(HostRequest::LoadSample("broken".into()))
        );
    }

    #[test]
    fn loading_samples_updates_the_generated_editor_state() {
        let (mut app, mut ui, diagnostics) = mounted_ui();
        let source = ui.as_mounted().widget("showcase.source").unwrap();

        assert!(load_sample(&mut app, &mut ui, diagnostics, "broken").unwrap());
        assert_eq!(
            app.root().input_line_text_value(source).as_deref(),
            Some(BROKEN_SAMPLE)
        );
        assert!(!load_sample(&mut app, &mut ui, diagnostics, "unknown").unwrap());
    }

    #[test]
    fn dedicated_editor_is_reused_and_becomes_the_live_validation_source() {
        let (mut app, ui, diagnostics) = mounted_ui();
        let embedded = ui.as_mounted().widget("showcase.source").unwrap();

        assert!(open_source_editor(&mut app, VALID_SAMPLE));
        assert_eq!(current_source(&app, embedded), VALID_SAMPLE);
        assert_eq!(
            app.root()
                .top_level_window_entries()
                .iter()
                .filter(|entry| entry.id == SOURCE_EDITOR_WINDOW_ID)
                .count(),
            1
        );

        assert!(
            app.root_mut()
                .set_input_line_text_value(SOURCE_EDITOR_ID, BROKEN_SAMPLE)
        );
        assert_eq!(current_source(&app, embedded), BROKEN_SAMPLE);
        assert!(open_source_editor(&mut app, VALID_SAMPLE));
        assert_eq!(current_source(&app, embedded), BROKEN_SAMPLE);
        assert_eq!(
            app.root()
                .top_level_window_entries()
                .iter()
                .filter(|entry| entry.id == SOURCE_EDITOR_WINDOW_ID)
                .count(),
            1
        );

        let mut ui = ui;
        assert!(load_sample(&mut app, &mut ui, diagnostics, "valid").unwrap());
        assert_eq!(current_source(&app, embedded), VALID_SAMPLE);
    }

    #[test]
    fn details_checkbox_owns_conditional_visibility_without_a_host_action() {
        let (mut app, mut ui, _) = mounted_ui();
        let details = ui.as_mounted().widget("showcase.details").unwrap();
        let summary = ui.as_mounted().widget("showcase.details_summary").unwrap();

        assert_eq!(app.root().check_boxes_checked_mask_value(details), Some(1));
        assert!(app.root().is_widget_active(summary));
        assert!(
            ui.as_mounted()
                .command_for_control_event(details, "changed")
                .is_none()
        );

        app.root_mut().set_focus(details);
        let command = app
            .handle_event(&Event::Key(KeyEvent::plain(KeyCode::Char(' '))))
            .expect("a user toggle emits an internal synchronization command");
        assert!(matches!(
            ui.dispatch_command(&mut app, command).unwrap(),
            showcase_ui::DispatchOutcome::LocalMutation { changed: true }
        ));
        assert_eq!(app.root().check_boxes_checked_mask_value(details), Some(0));
        assert!(!app.root().is_widget_active(summary));
    }

    #[test]
    fn minimum_terminal_size_keeps_inspector_workflow_visible_in_every_theme() {
        let (mut app, ui, _) = mounted_ui();
        for theme in [Theme::classic(), Theme::monochrome(), Theme::dark()] {
            app.set_theme(theme);
            let mut output = MemoryOutputDriver::new(Size::new(78, 25));
            app.render_with_output(&mut output).unwrap();
            let rendered_rows = output
                .surface()
                .unwrap()
                .rows()
                .map(|row| {
                    row.iter()
                        .map(|cell| cell.symbol.as_str())
                        .collect::<String>()
                })
                .collect::<Vec<_>>();
            let rendered = rendered_rows.join("\n");
            for text in [
                "Edit .fvui source",
                "FVUI source",
                "Validation results",
                "Validate",
                "Edit File",
                "Load Example",
                "Broken",
                "Details",
                "Theme:",
                "Quit",
            ] {
                assert!(
                    rendered.contains(text),
                    "minimum layout omitted {text:?}:\n{rendered}"
                );
            }
            let source_column = rendered_rows
                .iter()
                .find_map(|row| row.find("FVUI source"))
                .expect("source label column");
            let theme_column = rendered_rows
                .iter()
                .find_map(|row| row.find("Theme:"))
                .expect("theme label column");
            assert_eq!(theme_column, source_column);
        }
        assert!(ui.as_mounted().widget("showcase.source").is_some());
    }

    #[test]
    fn interactive_mnemonics_are_unique() {
        let source = include_str!("../ui/showcase.fvui");
        let mut mnemonics = Vec::new();
        let mut chars = source.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '~' {
                let mnemonic = chars.next().expect("mnemonic character follows marker");
                assert_eq!(chars.next(), Some('~'), "mnemonic marker is balanced");
                mnemonics.push(mnemonic.to_ascii_lowercase());
            }
        }
        mnemonics.sort_unstable();
        let count = mnemonics.len();
        mnemonics.dedup();
        assert_eq!(
            mnemonics.len(),
            count,
            "interactive mnemonics must be unique"
        );
        assert_eq!(mnemonics, ['b', 'c', 'd', 'e', 'f', 'k', 'm', 'q', 'v']);
    }
}
