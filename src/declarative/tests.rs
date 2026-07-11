use super::*;
use crate::core::CM_HELP;
use crate::{
    core::{Event, KeyCode, KeyEvent, Modifiers},
    widgets::Root,
};

fn rendered_text(root: &Root) -> String {
    root.render()
        .rows()
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn temp_declarative_path(label: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "fvision-{label}-{}-{}.fvui",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock is after unix epoch")
            .as_nanos()
    ));
    path
}

#[test]
fn form_dialog_builder_creates_semantic_dialog() {
    let form = dialog("User")
        .id(WidgetId::new(500))
        .form()
        .keyed_field(
            "name",
            "~N~ame",
            input()
                .id(WidgetId::new(510))
                .text("Ada")
                .max_len(40)
                .required(),
        )
        .keyed_field("city", "~C~ity", input().text("Zuerich").width(20))
        .buttons([button("~O~K").default(), button("~C~ancel").cancel()])
        .build();

    assert_eq!(form.id(), WidgetId::new(500));
    assert_eq!(form.fields().len(), 2);
    assert_eq!(form.field_input_id("name"), Some(WidgetId::new(510)));
    assert_eq!(form.field("city").map(FormField::label), Some("~C~ity"));
    assert!(form.dialog().bounds().size.width >= 26);
    assert!(form.dialog().bounds().size.height >= 10);
}

#[test]
fn help_context_aliases_match_existing_help_ctx_setters() {
    let spec = form_spec("Settings").with_help_context(42);
    assert_eq!(spec.help_context(), 42);

    let tabs = UiTabsSpec::new().with_help_context(43);
    assert_eq!(tabs.help_context(), 43);

    let window = UiWindowSpec::new("Workspace").with_help_context(44);
    assert_eq!(window.help_context(), 44);

    let model = FormModel::new("User")
        .with_help_context(45)
        .field(field("name", "~N~ame", input().with_help_context(46)))
        .action(button("~O~K").action("ok").default().with_help_context(47))
        .build();
    assert_eq!(model.dialog().help_ctx(), 45);
    assert_eq!(model.fields().len(), 1);
    assert_eq!(model.actions().len(), 1);
}

#[test]
fn form_dialog_renders_existing_controls() {
    let form = dialog("User")
        .id(WidgetId::new(600))
        .form()
        .field("~N~ame", input().text("Ada"))
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form);

    let text = rendered_text(&root);
    assert!(text.contains("User"));
    assert!(text.contains("Name"));
    assert!(text.contains("Ada"));
    assert!(text.contains("OK"));
    assert!(text.contains("Cancel"));
}

#[test]
fn reusable_field_descriptors_build_form_fields() {
    let name = field("name", "~N~ame", input().text("Ada"));
    let logs = field("logs", "~L~ogs", checkbox(true));
    let form = dialog("User")
        .id(WidgetId::new(620))
        .form()
        .form_fields([name, logs])
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(
        form.field("name").map(FormField::kind),
        Some(FormFieldKind::Text)
    );
    assert_eq!(
        form.field("logs").map(FormField::kind),
        Some(FormFieldKind::Bool)
    );
    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_bool("logs"), Some(true));
}

#[test]
fn reusable_field_descriptors_bind_each_control_kind() {
    let mut state = FormState::new();
    state.set("name", "Ada");
    state.set_bool("logs", true);
    state.set_usize("theme", 1);
    state.set_usize("mode", 2);
    let form = dialog("Settings")
        .id(WidgetId::new(630))
        .form()
        .form_fields([
            field("name", "~N~ame", input()).bind(&state),
            field("logs", "~L~ogs", checkbox(false)).bind(&state),
            field("theme", "~T~heme", choice(["Light", "Dark"])).bind(&state),
            field("mode", "~M~ode", select(["Auto", "Manual", "System"])).bind(&state),
        ])
        .build();
    let mut root = Root::new(Rect::new(0, 0, 70, 22));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    assert_eq!(values.get_usize("mode").expect("mode parses"), Some(2));
}

#[test]
fn form_model_builds_through_semantic_form_builder() {
    let model = form("Settings")
        .id(WidgetId::new(640))
        .input_width(18)
        .fields([
            field("name", "~N~ame", input().text("Ada")),
            field("logs", "~L~ogs", checkbox(true)),
        ])
        .actions([
            button("~A~pply").default().action("apply"),
            button("~C~ancel").cancel().action("cancel"),
        ]);
    assert_eq!(model.title(), "Settings");
    assert_eq!(model.field_descriptors().len(), 2);
    assert_eq!(model.field_descriptors()[0].key(), "name");

    let form = model.build();
    let mut root = Root::new(Rect::new(0, 0, 70, 20));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(
        form.field("name").map(FormField::kind),
        Some(FormFieldKind::Text)
    );
    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(
        form.action("apply").map(FormAction::role),
        Some(ButtonRole::Default)
    );
    assert_eq!(
        form.action("cancel").map(FormAction::command),
        Some(CM_CANCEL)
    );
}

#[test]
fn form_model_bind_preloads_all_field_descriptors() {
    let mut state = FormState::new();
    state.set("name", "Ada");
    state.set_bool("logs", true);
    state.set_usize("theme", 1);
    let form = form("Settings")
        .id(WidgetId::new(645))
        .fields([
            field("name", "~N~ame", input()),
            field("logs", "~L~ogs", checkbox(false)),
            field("theme", "~T~heme", select(["Light", "Dark"])),
        ])
        .bind(&state)
        .build();
    let mut root = Root::new(Rect::new(0, 0, 70, 20));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
}

#[test]
fn form_spec_builds_validated_form_model() {
    let spec = form_spec("Settings")
        .id(WidgetId::new(646))
        .input_width(18)
        .fields([
            FormFieldSpec::new(
                "name",
                "~N~ame",
                FormControlSpec::text("Ada").required().max_len(40),
            ),
            FormFieldSpec::checkbox("logs", "~L~ogs", true),
            FormFieldSpec::new(
                "age",
                "~A~ge",
                FormControlSpec::integer(37).range(0, 120).width(6),
            ),
            FormFieldSpec::new(
                "theme",
                "~T~heme",
                FormControlSpec::select(["Light", "Dark"]).selected(1),
            ),
        ])
        .actions([
            FormActionSpec::action("apply", "~A~pply").default(),
            FormActionSpec::action("cancel", "~C~ancel").cancel(),
        ]);

    assert!(spec.validate().is_ok());
    assert_eq!(spec.title(), "Settings");
    assert_eq!(spec.field_specs()[0].kind(), FormFieldKind::Text);
    assert_eq!(spec.field_specs()[2].state_type(), FormStateType::I64);

    let form = spec.build().expect("valid spec builds");
    let mut root = Root::new(Rect::new(0, 0, 70, 24));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    assert_eq!(
        form.action("apply").map(FormAction::role),
        Some(ButtonRole::Default)
    );
    assert_eq!(
        form.action("cancel").map(FormAction::command),
        Some(CM_CANCEL)
    );
}

#[test]
fn ui_spec_builds_semantic_form_nodes_into_widgets() {
    let spec = form_spec("Settings")
        .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
        .action(FormActionSpec::action("save", "~S~ave").default());
    let ui = ui().form(spec.clone());

    assert_eq!(ui.len(), 1);
    assert_eq!(ui.node_specs()[0].kind(), UiNodeKind::Form);
    assert_eq!(ui.node_specs()[0].form_spec(), Some(&spec));
    assert!(ui.validate().is_ok());

    let widgets = ui.clone().build().expect("ui spec builds");
    assert_eq!(widgets.len(), 1);
    assert!(matches!(widgets[0], WidgetNode::Dialog(_)));

    let mut root = Root::new(Rect::new(0, 0, 70, 20));
    ui.build_into_root(&mut root)
        .expect("ui spec builds into root");
}

#[test]
fn ui_spec_reports_invalid_child_specs_with_node_index() {
    let bad_form = form_spec("Bad").fields([
        FormFieldSpec::text("name", "~N~ame", "Ada"),
        FormFieldSpec::text("name", "~O~ther", "Grace"),
    ]);
    let ui = ui().form(form_spec("Ok")).form(bad_form);

    assert_eq!(
        ui.validate(),
        Err(UiSpecError::InvalidForm {
            index: 1,
            source: FormSpecError::DuplicateFieldKey {
                key: "name".to_string()
            }
        })
    );
    assert!(
        ui.build()
            .unwrap_err()
            .to_string()
            .contains("invalid form node at index 1")
    );
}

#[test]
fn ui_node_spec_accessors_cover_each_kind_and_unresolved_component_errors() {
    let component = UiNodeSpec::component(component_instance("Card"));
    let form =
        UiNodeSpec::form(form_spec("Profile").field(FormFieldSpec::text("name", "~N~ame", "Ada")));
    let section = UiNodeSpec::section(UiSectionSpec::new("Section").text(UiTextSpec::new("Body")));
    let tabs = UiNodeSpec::tabs(UiTabsSpec::new().page(UiTabPageSpec::new("Main")));
    let text = UiNodeSpec::text(UiTextSpec::new("Welcome"));
    let window = UiNodeSpec::window(UiWindowSpec::new("Workspace").text(UiTextSpec::new("Body")));

    assert_eq!(component.kind(), UiNodeKind::Component);
    assert!(component.component_spec().is_some());
    assert!(component.form_spec().is_none());
    assert!(component.section_spec().is_none());
    assert!(component.tabs_spec().is_none());
    assert!(component.text_spec().is_none());
    assert!(component.window_spec().is_none());

    assert_eq!(form.kind(), UiNodeKind::Form);
    assert_eq!(form.form_spec().map(FormSpec::title), Some("Profile"));
    assert_eq!(section.kind(), UiNodeKind::Section);
    assert_eq!(
        section.section_spec().map(UiSectionSpec::title),
        Some("Section")
    );
    assert_eq!(tabs.kind(), UiNodeKind::Tabs);
    assert_eq!(
        tabs.tabs_spec()
            .and_then(|tabs| tabs.page_specs().first())
            .map(UiTabPageSpec::title),
        Some("Main")
    );
    assert_eq!(text.kind(), UiNodeKind::Text);
    assert_eq!(text.text_spec().map(UiTextSpec::text), Some("Welcome"));
    assert_eq!(window.kind(), UiNodeKind::Window);
    assert_eq!(
        window.window_spec().map(UiWindowSpec::title),
        Some("Workspace")
    );

    let error = component.build().unwrap_err();
    assert_eq!(
        error,
        UiSpecError::UnresolvedComponent {
            index: 0,
            name: "Card".to_string(),
        }
    );
    assert_eq!(
        error.to_string(),
        "unresolved component node `Card` at index 0; expand with a component registry before building widgets"
    );
    assert!(error.source().is_none());
}

#[test]
fn ui_text_spec_wraps_blank_lines_long_words_and_prefers_explicit_ids() {
    let text = UiTextSpec::new("alpha\n\nabcdefghij").id(WidgetId::new(777));

    assert_eq!(text.id_hint(), Some(WidgetId::new(777)));
    assert_eq!(text.preferred_height(0), 0);
    assert_eq!(text.preferred_height(5), 4);

    let node = text.build_with_bounds(WidgetId::new(778), Rect::new(1, 2, 5, 4));
    assert_eq!(node.id(), WidgetId::new(777));
    assert_eq!(node.bounds(), Rect::new(1, 2, 5, 4));
}

#[test]
fn ui_layout_spec_exposes_schema_and_traverses_nested_nodes() {
    let form = form_spec("Profile")
        .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
        .action(FormActionSpec::action("save", "~S~ave").default());
    let layout = column()
        .id(WidgetId::new(760))
        .gap(2)
        .padding(UiPadding::new(1, 2, 3, 4))
        .align(UiLayoutAlignment::Center)
        .text(UiTextSpec::new("Intro"))
        .form(form.clone());
    let ui = ui().layout(layout.clone());

    assert_eq!(ui.node_specs()[0].kind(), UiNodeKind::Layout);
    assert_eq!(ui.node_specs()[0].layout_spec(), Some(&layout));
    let schema = ui.schema().layout_schema(0).expect("layout schema");
    assert_eq!(schema.direction(), UiLayoutDirection::Column);
    assert_eq!(schema.id_hint(), Some(WidgetId::new(760)));
    assert_eq!(schema.gap(), 2);
    assert_eq!(schema.padding(), UiPadding::new(1, 2, 3, 4));
    assert_eq!(schema.alignment(), UiLayoutAlignment::Center);
    assert_eq!(schema.len(), 2);
    assert_eq!(
        ui.state_schema()
            .map(|field| {
                (
                    field.node_index(),
                    field.node_kind(),
                    field.form_title(),
                    field.field().key(),
                )
            })
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Layout, "Profile", "name")]
    );
    assert_eq!(
        ui.action_schema()
            .map(|action| {
                (
                    action.node_index(),
                    action.node_kind(),
                    action.form_title(),
                    action.action().key(),
                )
            })
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Layout, "Profile", "save")]
    );
}

#[test]
fn ui_layout_lowering_places_column_and_row_children() {
    let column_widgets = ui()
        .column(
            column()
                .padding(UiPadding::new(1, 2, 3, 4))
                .gap(2)
                .text(UiTextSpec::new("Alpha"))
                .text(UiTextSpec::new("Beta")),
        )
        .build()
        .expect("column layout builds");

    assert_eq!(column_widgets.len(), 1);
    assert!(matches!(&column_widgets[0], WidgetNode::Window(window) if window.title() == "Layout"));

    let row_widgets = ui()
        .row(
            row()
                .padding(UiPadding::symmetric(1, 1))
                .gap(2)
                .text(UiTextSpec::new("Left"))
                .text(UiTextSpec::new("Right")),
        )
        .build()
        .expect("row layout builds");

    assert_eq!(row_widgets.len(), 1);
    assert!(matches!(&row_widgets[0], WidgetNode::Window(window) if window.title() == "Layout"));
}

#[test]
fn ui_node_direct_builds_and_error_sources_cover_lowering_edges() {
    let text_ui = UiSpec::new().nodes([
        UiNodeSpec::from(UiTextSpec::new("First")),
        UiNodeSpec::from(UiTextSpec::new("Second")),
    ]);

    assert_eq!(text_ui.len(), 2);
    assert!(!text_ui.is_empty());
    let text_widgets = text_ui.build().expect("text-only UI builds");
    assert_eq!(
        text_widgets
            .iter()
            .map(|widget| (widget.id(), widget.bounds()))
            .collect::<Vec<_>>(),
        vec![
            (WidgetId::new(30_000), Rect::new(0, 0, 60, 1)),
            (WidgetId::new(30_010), Rect::new(0, 1, 60, 1)),
        ]
    );

    let form_node =
        UiNodeSpec::from(form_spec("Profile").field(FormFieldSpec::text("name", "~N~ame", "Ada")))
            .build()
            .expect("form node builds");
    assert!(matches!(
        form_node,
        WidgetNode::Dialog(ref dialog) if dialog.title() == "Profile"
    ));

    let section_node = UiNodeSpec::from(
        UiSectionSpec::new("Section")
            .id(WidgetId::new(700))
            .text(UiTextSpec::new("Body")),
    )
    .build()
    .expect("section node builds");
    assert!(matches!(
        section_node,
        WidgetNode::Window(ref window)
            if window.id() == WidgetId::new(700)
                && window.title() == "Section"
                && window.bounds() == Rect::new(0, 0, 60, 18)
    ));

    let tabs_node = UiNodeSpec::from(
        UiTabsSpec::new()
            .id(WidgetId::new(710))
            .help_ctx(44)
            .render_mode(TabRenderMode::Compact)
            .page(
                UiTabPageSpec::new("~M~ain")
                    .shortcut('m')
                    .default_focus(WidgetId::new(711))
                    .text(UiTextSpec::new("Body")),
            ),
    )
    .build()
    .expect("tabs node builds");
    assert!(matches!(
        tabs_node,
        WidgetNode::Tab(ref tab)
            if tab.id() == WidgetId::new(710)
                && tab.bounds() == Rect::new(0, 0, 60, 18)
                && tab.help_ctx() == 44
                && tab.active_page() == 0
    ));

    let layout_node = UiNodeSpec::from(
        row()
            .id(WidgetId::new(715))
            .gap(1)
            .text(UiTextSpec::new("Left"))
            .text(UiTextSpec::new("Right")),
    )
    .build()
    .expect("layout node builds");
    assert!(matches!(
        layout_node,
        WidgetNode::Window(ref window)
            if window.id() == WidgetId::new(715)
                && window.title() == "Layout"
                && window.bounds() == Rect::new(0, 0, 60, 18)
    ));

    let window_node = UiNodeSpec::from(
        UiWindowSpec::new("Workspace")
            .id(WidgetId::new(720))
            .help_ctx(55)
            .text(UiTextSpec::new("Body")),
    )
    .build()
    .expect("window node builds");
    assert!(matches!(
        window_node,
        WidgetNode::Window(ref window)
            if window.id() == WidgetId::new(720)
                && window.title() == "Workspace"
                && window.help_ctx() == 55
    ));

    let invalid_tabs = UiNodeSpec::tabs(
        UiTabsSpec::new().page(UiTabPageSpec::new("Broken").component(component_instance(""))),
    )
    .build()
    .expect_err("invalid tab page reports nested source");
    assert!(std::error::Error::source(&invalid_tabs).is_some());
    assert_eq!(
        invalid_tabs,
        UiSpecError::InvalidTabPage {
            index: 0,
            source: Box::new(UiSpecError::InvalidComponent {
                index: 0,
                source: UiComponentInstanceError::EmptyComponentName,
            }),
        }
    );
}

#[test]
fn ui_spec_builds_window_nodes_with_semantic_children() {
    let form = form_spec("Profile")
        .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
        .action(FormActionSpec::action("save", "~S~ave").default());
    let window = UiWindowSpec::new("Workspace")
        .id(WidgetId::new(654))
        .size(64, 20)
        .form(form.clone());
    let ui = ui().window(window.clone());

    assert_eq!(ui.len(), 1);
    assert_eq!(ui.node_specs()[0].kind(), UiNodeKind::Window);
    assert_eq!(ui.node_specs()[0].window_spec(), Some(&window));
    assert!(ui.validate().is_ok());

    let widgets = ui.build().expect("window UI spec builds");
    assert_eq!(widgets.len(), 1);
    match &widgets[0] {
        WidgetNode::Window(window) => {
            assert_eq!(window.title(), "Workspace");
            assert_eq!(window.bounds().size, crate::core::Size::new(58, 16));
        }
        other => panic!("expected window node, got {other:?}"),
    }
}

#[test]
fn ui_window_form_children_render_as_flattened_content() {
    let ui = ui().window(
        UiWindowSpec::new("Workspace").size(70, 20).form(
            form_spec("ProfileTitle")
                .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                .action(FormActionSpec::action("save", "~S~ave").default()),
        ),
    );
    let mut root = Root::new(Rect::new(0, 0, 80, 25));

    ui.build_into_root(&mut root)
        .expect("window UI spec builds into root");
    let text = rendered_text(&root);

    assert!(text.contains("Workspace"));
    assert!(text.contains("Name"));
    assert!(text.contains("Ada"));
    assert!(text.contains("Save"));
    assert!(!text.contains("ProfileTitle"));
}

#[test]
fn ui_window_multiple_form_children_stack_without_overlapping() {
    let ui = ui().window(
        UiWindowSpec::new("Workspace")
            .size(70, 24)
            .form(form_spec("Profile").field(FormFieldSpec::text("name", "~N~ame", "Ada")))
            .form(form_spec("Address").field(FormFieldSpec::text("city", "~C~ity", "Berlin"))),
    );
    let mut root = Root::new(Rect::new(0, 0, 80, 28));

    ui.build_into_root(&mut root)
        .expect("window UI spec builds into root");
    let text = rendered_text(&root);

    assert!(text.contains("Name"));
    assert!(text.contains("Ada"));
    assert!(text.contains("City"));
    assert!(text.contains("Berlin"));
    assert!(!text.contains("Profile"));
    assert!(!text.contains("Address"));
}

#[test]
fn ui_text_nodes_render_as_semantic_window_content() {
    let ui = ui().window(
        UiWindowSpec::new("Workspace")
            .size(70, 20)
            .text(UiTextSpec::new("Edit the profile fields below."))
            .form(form_spec("Profile").field(FormFieldSpec::text("name", "~N~ame", "Ada"))),
    );
    let mut root = Root::new(Rect::new(0, 0, 80, 25));

    ui.build_into_root(&mut root)
        .expect("text-bearing window UI spec builds into root");
    let text = rendered_text(&root);

    assert!(text.contains("Workspace"));
    assert!(text.contains("Edit the profile fields below."));
    assert!(text.contains("Name"));
    assert!(text.contains("Ada"));
}

#[test]
fn ui_sections_render_as_semantic_window_content() {
    let ui = ui().window(
        UiWindowSpec::new("Workspace").size(70, 22).section(
            UiSectionSpec::new("Profile")
                .text(UiTextSpec::new("Edit the profile fields below."))
                .form(form_spec("Details").field(FormFieldSpec::text("name", "~N~ame", "Ada"))),
        ),
    );
    let mut root = Root::new(Rect::new(0, 0, 80, 25));

    ui.build_into_root(&mut root)
        .expect("section-bearing window UI spec builds into root");
    let text = rendered_text(&root);

    assert!(text.contains("Workspace"));
    assert!(text.contains("Profile"));
    assert!(text.contains("Edit the profile fields below."));
    assert!(text.contains("Name"));
    assert!(text.contains("Ada"));
}

#[test]
fn ui_tabs_render_existing_controls_as_semantic_pages() {
    let ui = ui().window(
        UiWindowSpec::new("Workspace").size(76, 24).tabs(
            UiTabsSpec::new()
                .render_mode(TabRenderMode::Compact)
                .page(
                    UiTabPageSpec::new("~G~eneral")
                        .text(UiTextSpec::new("Edit profile data"))
                        .form(
                            form_spec("Profile")
                                .field(FormFieldSpec::text("name", "~N~ame", "Ada")),
                        ),
                )
                .page(UiTabPageSpec::new("~O~ptions").form(
                    form_spec("Options").field(FormFieldSpec::checkbox("logs", "~L~ogs", true)),
                )),
        ),
    );
    let mut root = Root::new(Rect::new(0, 0, 80, 28));

    ui.build_into_root(&mut root)
        .expect("tab-bearing window UI spec builds into root");
    let text = rendered_text(&root);

    assert!(text.contains("Workspace"));
    assert!(text.contains("General"));
    assert!(text.contains("Options"));
    assert!(text.contains("Edit profile data"));
    assert!(text.contains("Name"));
    assert!(text.contains("Ada"));
}

#[test]
fn ui_spec_reports_invalid_window_child_specs_with_nested_index() {
    let bad_form = form_spec("Bad").fields([
        FormFieldSpec::text("name", "~N~ame", "Ada"),
        FormFieldSpec::text("name", "~O~ther", "Grace"),
    ]);
    let ui = ui().window(
        UiWindowSpec::new("Workspace")
            .form(form_spec("Ok"))
            .form(bad_form),
    );

    assert_eq!(
        ui.validate(),
        Err(UiSpecError::InvalidWindow {
            index: 0,
            source: Box::new(UiSpecError::InvalidForm {
                index: 1,
                source: FormSpecError::DuplicateFieldKey {
                    key: "name".to_string()
                }
            })
        })
    );
    assert!(
        ui.build()
            .unwrap_err()
            .to_string()
            .contains("invalid window node at index 0: invalid form node at index 1")
    );
}

#[test]
fn ui_spec_binds_form_nodes_from_shared_state() {
    let spec = form_spec("Settings")
        .fields([
            FormFieldSpec::new(
                "name",
                "~N~ame",
                FormControlSpec::text("Ada").required().max_len(5),
            ),
            FormFieldSpec::integer("age", "~A~ge", 37),
        ])
        .action(FormActionSpec::action("save", "~S~ave").default());
    let valid = FormState::from_pairs([("name", "Grace"), ("age", "48")]);
    let bound = ui()
        .form(spec.clone())
        .bind_checked(&valid)
        .expect("valid state binds");
    let initial = bound.node_specs()[0]
        .form_spec()
        .expect("node is a form")
        .initial_state();
    assert_eq!(
        initial.require_string("name").expect("name exists"),
        "Grace"
    );
    assert_eq!(initial.require_i64("age").expect("age parses"), 48);
    assert!(bound.validate_state(&valid).is_ok());

    let invalid = FormState::from_pairs([("name", "Longer"), ("age", "old")]);
    assert!(
        ui().form(spec.clone())
            .bind_checked(&invalid)
            .unwrap_err()
            .message()
            .contains("exceeds maximum 5")
    );

    let tolerant = ui().form(spec).bind(&invalid);
    let initial = tolerant.node_specs()[0]
        .form_spec()
        .expect("node is a form")
        .initial_state();
    assert_eq!(
        initial.require_string("name").expect("name exists"),
        "Longer"
    );
    assert_eq!(initial.require_i64("age").expect("age parses"), 37);
}

#[test]
fn ui_spec_window_nodes_bind_state_through_semantic_children() {
    let spec = form_spec("Settings")
        .field(FormFieldSpec::new(
            "name",
            "~N~ame",
            FormControlSpec::text("Ada").required().max_len(5),
        ))
        .action(FormActionSpec::action("save", "~S~ave").default());
    let valid = FormState::from_pairs([("name", "Grace")]);
    let bound = ui()
        .window(UiWindowSpec::new("Workspace").form(spec.clone()))
        .bind_checked(&valid)
        .expect("valid nested state binds");
    let form = bound.node_specs()[0]
        .window_spec()
        .expect("node is a window")
        .node_specs()[0]
        .form_spec()
        .expect("child node is a form");

    assert_eq!(
        form.initial_state()
            .require_string("name")
            .expect("name exists"),
        "Grace"
    );

    let invalid = FormState::from_pairs([("name", "Longer")]);
    assert!(
        ui().window(UiWindowSpec::new("Workspace").form(spec))
            .bind_checked(&invalid)
            .unwrap_err()
            .message()
            .contains("exceeds maximum 5")
    );
}

#[test]
fn ui_spec_section_and_tab_nodes_bind_state_through_semantic_children() {
    let profile = form_spec("Profile").field(FormFieldSpec::new(
        "name",
        "~N~ame",
        FormControlSpec::text("Ada").required().max_len(5),
    ));
    let flags = form_spec("Flags").field(FormFieldSpec::checkbox("logs", "~L~ogs", false));
    let spec = ui()
        .section(UiSectionSpec::new("Account").form(profile.clone()))
        .tabs(UiTabsSpec::new().page(UiTabPageSpec::new("~F~lags").form(flags)));
    let mut valid = FormState::new();
    valid.set("name", "Grace");
    valid.set_bool("logs", true);

    let bound = spec
        .clone()
        .bind_checked(&valid)
        .expect("valid nested section and tab state binds");
    assert!(bound.validate_state(&valid).is_ok());

    let section_form = bound.node_specs()[0]
        .section_spec()
        .expect("first node is a section")
        .node_specs()[0]
        .form_spec()
        .expect("section child is a form");
    assert_eq!(
        section_form
            .initial_state()
            .require_string("name")
            .expect("name exists"),
        "Grace"
    );
    let tab_form = bound.node_specs()[1]
        .tabs_spec()
        .expect("second node is tabs")
        .page_specs()[0]
        .node_specs()[0]
        .form_spec()
        .expect("tab child is a form");
    assert!(
        tab_form
            .initial_state()
            .require_bool("logs")
            .expect("logs exists")
    );

    let invalid = FormState::from_pairs([("name", "Longer")]);
    assert!(
        spec.bind_checked(&invalid)
            .unwrap_err()
            .message()
            .contains("exceeds maximum 5")
    );
}

#[test]
fn ui_spec_schema_flattens_state_and_action_metadata() {
    let spec = ui()
        .form(
            form_spec("Profile")
                .state("ProfileState")
                .fields([
                    FormFieldSpec::new("name", "~N~ame", FormControlSpec::text("Ada").required()),
                    FormFieldSpec::checkbox("logs", "~L~ogs", true),
                ])
                .action(FormActionSpec::action("save", "~S~ave").default()),
        )
        .form(
            form_spec("Preferences")
                .field(FormFieldSpec::new(
                    "theme",
                    "~T~heme",
                    FormControlSpec::select(["Light", "Dark"]).selected(1),
                ))
                .action(FormActionSpec::action("close", "~C~lose").cancel()),
        );
    let schema = spec.schema();

    assert_eq!(schema.len(), 2);
    assert!(!schema.is_empty());
    assert_eq!(schema.node_specs(), spec.node_specs());
    let nodes = schema.node_schema().collect::<Vec<_>>();
    assert_eq!(nodes[0].index(), 0);
    assert_eq!(nodes[0].kind(), UiNodeKind::Form);
    assert_eq!(
        nodes[0]
            .form_schema()
            .expect("first node is a form")
            .state_name(),
        Some("ProfileState")
    );
    assert_eq!(
        schema
            .form_schema(1)
            .expect("second node is a form")
            .title(),
        "Preferences"
    );
    assert!(schema.node(2).is_none());
    assert!(schema.form_schema(2).is_none());

    assert_eq!(
        schema
            .state_schema()
            .map(|field| (
                field.node_index(),
                field.node_kind(),
                field.form_title(),
                field.key(),
                field.label(),
                field.state_type(),
                field.required(),
                field.field(),
            ))
            .collect::<Vec<_>>(),
        vec![
            (
                0,
                UiNodeKind::Form,
                "Profile",
                "name",
                "~N~ame",
                FormStateType::String,
                true,
                FormStateField::new("name", "~N~ame", FormStateType::String, true),
            ),
            (
                0,
                UiNodeKind::Form,
                "Profile",
                "logs",
                "~L~ogs",
                FormStateType::Bool,
                false,
                FormStateField::new("logs", "~L~ogs", FormStateType::Bool, false),
            ),
            (
                1,
                UiNodeKind::Form,
                "Preferences",
                "theme",
                "~T~heme",
                FormStateType::Usize,
                false,
                FormStateField::new("theme", "~T~heme", FormStateType::Usize, false),
            ),
        ]
    );

    assert_eq!(
        spec.action_schema()
            .map(|action| (
                action.node_index(),
                action.node_kind(),
                action.form_title(),
                action.key(),
                action.label(),
                action.role(),
                action.command_hint(),
                action.width_hint(),
                action.action(),
            ))
            .collect::<Vec<_>>(),
        vec![
            (
                0,
                UiNodeKind::Form,
                "Profile",
                "save",
                "~S~ave",
                ButtonRole::Default,
                None,
                None,
                FormActionBinding::new("save", "~S~ave", ButtonRole::Default, None, None),
            ),
            (
                1,
                UiNodeKind::Form,
                "Preferences",
                "close",
                "~C~lose",
                ButtonRole::Cancel,
                None,
                None,
                FormActionBinding::new("close", "~C~lose", ButtonRole::Cancel, None, None),
            ),
        ]
    );

    let valid = FormState::from_pairs([("name", "Grace"), ("theme", "1")]);
    assert!(schema.validate_state(&valid).is_ok());
    assert!(spec.schema().validate_state(&valid).is_ok());

    let invalid = FormState::from_pairs([("theme", "9")]);
    assert!(
        schema
            .validate_state(&invalid)
            .unwrap_err()
            .message()
            .contains("missing form value `name`")
    );
}

#[test]
fn ui_spec_schema_exposes_text_nodes_without_state_or_actions() {
    let spec = ui()
        .text(UiTextSpec::new("Welcome").id(WidgetId::new(659)))
        .form(
            form_spec("Profile")
                .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                .action(FormActionSpec::action("save", "~S~ave").default()),
        );
    let schema = spec.schema();

    assert_eq!(schema.len(), 2);
    assert_eq!(
        schema
            .node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Text), (1, UiNodeKind::Form)]
    );
    let text = schema.text_schema(0).expect("first node is text");
    assert_eq!(text.text(), "Welcome");
    assert_eq!(text.id_hint(), Some(WidgetId::new(659)));
    assert!(schema.form_schema(0).is_none());
    assert!(schema.text_schema(1).is_none());
    assert_eq!(
        schema
            .state_schema()
            .map(|field| field.key())
            .collect::<Vec<_>>(),
        vec!["name"]
    );
    assert_eq!(
        schema
            .action_schema()
            .map(|action| action.key())
            .collect::<Vec<_>>(),
        vec!["save"]
    );
}

#[test]
fn ui_spec_schema_exposes_sections_with_flattened_state_and_actions() {
    let spec = ui().section(
        UiSectionSpec::new("Profile section")
            .id(WidgetId::new(660))
            .text(UiTextSpec::new("Edit profile data"))
            .form(
                form_spec("Profile")
                    .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                    .action(FormActionSpec::action("save", "~S~ave").default()),
            ),
    );
    let schema = spec.schema();

    assert_eq!(schema.len(), 1);
    assert_eq!(
        schema
            .node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Section)]
    );
    let section = schema.section_schema(0).expect("first node is a section");
    assert_eq!(section.title(), "Profile section");
    assert_eq!(section.id_hint(), Some(WidgetId::new(660)));
    assert_eq!(
        section
            .node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Text), (1, UiNodeKind::Form)]
    );
    assert_eq!(
        schema
            .state_schema()
            .map(|field| {
                (
                    field.node_index(),
                    field.node_kind(),
                    field.form_title(),
                    field.key(),
                )
            })
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Section, "Profile", "name")]
    );
    assert_eq!(
        schema
            .action_schema()
            .map(|action| {
                (
                    action.node_index(),
                    action.node_kind(),
                    action.form_title(),
                    action.key(),
                )
            })
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Section, "Profile", "save")]
    );
}

#[test]
fn ui_spec_schema_exposes_tabs_pages_with_flattened_state_and_actions() {
    let spec = ui().tabs(
        UiTabsSpec::new()
            .id(WidgetId::new(663))
            .help_ctx(7)
            .render_mode(TabRenderMode::Compact)
            .page(
                UiTabPageSpec::new("~G~eneral").shortcut('g').form(
                    form_spec("Profile")
                        .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                        .action(FormActionSpec::action("save", "~S~ave").default()),
                ),
            )
            .page(
                UiTabPageSpec::new("~A~dvanced")
                    .disabled(true)
                    .text(UiTextSpec::new("Not available")),
            ),
    );
    let schema = spec.schema();

    assert_eq!(
        schema
            .node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Tabs)]
    );
    let tabs = schema.tabs_schema(0).expect("first node is tabs");
    assert_eq!(tabs.id_hint(), Some(WidgetId::new(663)));
    assert_eq!(tabs.help_context(), 7);
    assert_eq!(tabs.render_mode(), TabRenderMode::Compact);
    assert_eq!(tabs.len(), 2);
    let first_page = tabs.page(0).expect("first page exists");
    assert_eq!(first_page.title(), "~G~eneral");
    assert_eq!(first_page.shortcut_hint(), Some('g'));
    assert!(!first_page.disabled());
    assert_eq!(
        first_page
            .node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Form)]
    );
    assert!(tabs.page(1).expect("second page exists").disabled());
    assert_eq!(
        schema
            .state_schema()
            .map(|field| {
                (
                    field.node_index(),
                    field.node_kind(),
                    field.form_title(),
                    field.key(),
                )
            })
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Tabs, "Profile", "name")]
    );
    assert_eq!(
        schema
            .action_schema()
            .map(|action| {
                (
                    action.node_index(),
                    action.node_kind(),
                    action.form_title(),
                    action.key(),
                )
            })
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Tabs, "Profile", "save")]
    );
}

#[test]
fn ui_spec_schema_flattens_window_child_state_and_action_metadata() {
    let spec = ui().window(
        UiWindowSpec::new("Workspace")
            .id(WidgetId::new(655))
            .text(UiTextSpec::new("Profile settings"))
            .form(
                form_spec("Profile")
                    .field(FormFieldSpec::new(
                        "name",
                        "~N~ame",
                        FormControlSpec::text("Ada").required(),
                    ))
                    .action(FormActionSpec::action("save", "~S~ave").default()),
            )
            .form(
                form_spec("Preferences")
                    .field(FormFieldSpec::checkbox("logs", "~L~ogs", true))
                    .action(FormActionSpec::action("close", "~C~lose").cancel()),
            ),
    );
    let schema = spec.schema();
    let window_schema = schema.window_schema(0).expect("root node is a window");

    assert_eq!(window_schema.title(), "Workspace");
    assert_eq!(window_schema.id_hint(), Some(WidgetId::new(655)));
    assert_eq!(window_schema.len(), 3);
    assert_eq!(
        window_schema
            .node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![
            (0, UiNodeKind::Text),
            (1, UiNodeKind::Form),
            (2, UiNodeKind::Form),
        ]
    );
    assert_eq!(
        window_schema
            .node_schema()
            .next()
            .and_then(|node| node.text_schema())
            .expect("first child is text")
            .text(),
        "Profile settings"
    );

    assert_eq!(
        schema
            .state_schema()
            .map(|field| (
                field.node_index(),
                field.node_kind(),
                field.form_title(),
                field.key(),
                field.required(),
            ))
            .collect::<Vec<_>>(),
        vec![
            (0, UiNodeKind::Window, "Profile", "name", true),
            (0, UiNodeKind::Window, "Preferences", "logs", false),
        ]
    );
    assert_eq!(
        spec.action_schema()
            .map(|action| {
                (
                    action.node_index(),
                    action.node_kind(),
                    action.form_title(),
                    action.key(),
                    action.role(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            (
                0,
                UiNodeKind::Window,
                "Profile",
                "save",
                ButtonRole::Default,
            ),
            (
                0,
                UiNodeKind::Window,
                "Preferences",
                "close",
                ButtonRole::Cancel,
            ),
        ]
    );

    let valid = FormState::from_pairs([("name", "Grace"), ("logs", "false")]);
    assert!(window_schema.validate_state(&valid).is_ok());
    assert!(schema.validate_state(&valid).is_ok());
}

#[test]
fn form_spec_bind_preloads_all_control_kinds_from_state() {
    let mut state = FormState::new();
    state.set("name", "Grace");
    state.set_i64("age", 48);
    state.set_bool("logs", true);
    state.set_usize("theme", 1);
    state.set_usize("mode", 2);
    let spec = crate::form_spec! {
        title: "Settings",
        id: WidgetId::new(648),
        fields: {
            text name: "~N~ame" = "Ada";
            integer age: "~A~ge" = 37, range(0, 120);
            checkbox logs: "~L~ogs" = false;
            choice theme: "~T~heme" = ["Light", "Dark"];
            select mode: "~M~ode" = ["Auto", "Manual", "System"];
        },
    }
    .bind(&state);
    let form = spec.build().expect("bound spec builds");
    let mut root = Root::new(Rect::new(0, 0, 74, 28));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get("name"), Some("Grace"));
    assert_eq!(values.get_i64("age").expect("age parses"), Some(48));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    assert_eq!(values.get_usize("mode").expect("mode parses"), Some(2));
}

#[test]
fn form_spec_initial_state_reports_current_field_defaults() {
    let spec = crate::form_spec! {
        title: "Settings",
        fields: {
            text name: "~N~ame" = "Ada";
            integer age: "~A~ge" = 37;
            checkbox logs: "~L~ogs" = true;
            choice theme: "~T~heme" = ["Light", "Dark"], selected(1);
            select mode: "~M~ode" = ["Auto", "Manual", "System"], selected(2);
        },
    };

    assert_eq!(spec.field_specs()[0].initial_value(), "Ada");
    assert_eq!(spec.field_specs()[1].initial_value(), "37");
    assert_eq!(spec.field_specs()[2].initial_value(), "true");
    assert_eq!(spec.field_specs()[3].initial_value(), "1");
    assert_eq!(spec.field_specs()[4].initial_value(), "2");

    let initial = spec.initial_state();
    assert_eq!(initial.require_string("name").expect("name exists"), "Ada");
    assert_eq!(initial.require_i64("age").expect("age parses"), 37);
    assert!(initial.require_bool("logs").expect("logs parses"));
    assert_eq!(initial.require_usize("theme").expect("theme parses"), 1);
    assert_eq!(initial.require_usize("mode").expect("mode parses"), 2);
}

#[test]
fn form_spec_state_fields_describe_adapter_schema() {
    let spec = crate::form_spec! {
        title: "Settings",
        state: SettingsState,
        fields: {
            text name: "~N~ame" = "Ada", required;
            integer age: "~A~ge" = 37;
            checkbox logs: "~L~ogs" = true;
            choice theme: "~T~heme" = ["Light", "Dark"], selected(1);
            select mode: "~M~ode" = ["Auto", "Manual", "System"], selected(2);
        },
    };

    assert_eq!(
        spec.state_fields().collect::<Vec<_>>(),
        vec![
            ("name", FormStateType::String),
            ("age", FormStateType::I64),
            ("logs", FormStateType::Bool),
            ("theme", FormStateType::Usize),
            ("mode", FormStateType::Usize),
        ]
    );
    assert_eq!(
        spec.state_schema().collect::<Vec<_>>(),
        vec![
            FormStateField::new("name", "~N~ame", FormStateType::String, true),
            FormStateField::new("age", "~A~ge", FormStateType::I64, false),
            FormStateField::new("logs", "~L~ogs", FormStateType::Bool, false),
            FormStateField::new("theme", "~T~heme", FormStateType::Usize, false),
            FormStateField::new("mode", "~M~ode", FormStateType::Usize, false),
        ]
    );
    let name_schema = spec.field_specs()[0].state_field();
    assert_eq!(name_schema.key(), "name");
    assert_eq!(name_schema.label(), "~N~ame");
    assert_eq!(name_schema.state_type(), FormStateType::String);
    assert!(name_schema.required());
    assert!(spec.field_specs()[0].required_value());
    assert_eq!(
        spec.field_specs()[0].control().state_type(),
        FormStateType::String
    );
    assert!(spec.field_specs()[0].control().required_value());
}

#[test]
fn form_control_specs_expose_authored_values_and_hints() {
    let text = FormControlSpec::text("secret")
        .required()
        .password(true)
        .max_len(12)
        .width(20);
    assert_eq!(text.text_value(), Some("secret"));
    assert_eq!(text.max_len_value(), Some(12));
    assert!(text.password_value());
    assert!(text.required_value());
    assert_eq!(text.width_value(), Some(20));
    assert_eq!(text.width_hint(), Some(20));
    assert_eq!(text.integer_value(), None);
    assert_eq!(text.items(), None);

    let integer = FormControlSpec::integer(37).range(0, 120).width(6);
    assert_eq!(integer.integer_value(), Some(37));
    assert_eq!(integer.range_value(), Some((0, 120)));
    assert_eq!(integer.width_value(), Some(6));
    assert_eq!(integer.text_value(), None);
    assert_eq!(integer.checked_value(), None);
    assert_eq!(integer.max_len_value(), None);
    assert!(!integer.password_value());

    let checkbox = FormControlSpec::checkbox(true).width(10);
    assert_eq!(checkbox.checked_value(), Some(true));
    assert_eq!(checkbox.width_hint(), Some(10));
    assert_eq!(checkbox.selected_value(), None);

    let choice = FormControlSpec::choice(["Light", "Dark"])
        .selected(1)
        .width(18)
        .height(2);
    assert_eq!(
        choice.items(),
        Some(&["Light".to_string(), "Dark".to_string()][..])
    );
    assert_eq!(choice.selected_value(), Some(1));
    assert_eq!(choice.width_hint(), Some(18));
    assert_eq!(choice.height_value(), Some(2));
    assert_eq!(choice.height_hint(), Some(2));

    let select = FormControlSpec::select(["Auto", "Manual"])
        .selected(1)
        .width(16);
    assert_eq!(
        select.items(),
        Some(&["Auto".to_string(), "Manual".to_string()][..])
    );
    assert_eq!(select.selected_value(), Some(1));
    assert_eq!(select.width_hint(), Some(16));
    assert_eq!(select.height_hint(), None);
}

#[test]
fn form_spec_schema_exposes_complete_borrowed_metadata() {
    let width = AxisSizePolicy::new(AxisSizeTarget::Percent(60))
        .with_minimum(42)
        .with_maximum(90);
    let height = AxisSizePolicy::new(AxisSizeTarget::Content).with_minimum(14);
    let spec = crate::form_spec! {
        title: "Settings",
        state: SettingsState,
        id: WidgetId::new(902),
        width: width,
        height: height,
        viewport_margin: LayoutInsets::symmetric(2, 4),
        help_ctx: 88,
        label_width: 12,
        input_width: 20,
        fields: {
            text name: "~N~ame" = "Ada", required;
            select mode: "~M~ode" = ["Auto", "Manual"], selected(1);
        },
        actions: {
            default save: "~S~ave";
            cancel cancel: "~C~ancel";
            button "~H~elp";
        },
    };

    let schema: FormSpecSchema<'_> = spec.schema();
    assert_eq!(schema.title(), "Settings");
    assert_eq!(schema.state_name(), Some("SettingsState"));
    assert_eq!(schema.id_hint(), Some(WidgetId::new(902)));
    assert_eq!(schema.width_policy(), Some(width));
    assert_eq!(schema.height_policy(), Some(height));
    assert_eq!(schema.viewport_margin(), LayoutInsets::symmetric(2, 4));
    assert_eq!(schema.help_context(), 88);
    assert_eq!(schema.label_width_hint(), Some(12));
    assert_eq!(schema.input_width_hint(), Some(20));
    assert_eq!(schema.field_specs(), spec.field_specs());
    assert_eq!(schema.action_specs(), spec.action_specs());
    assert_eq!(
        schema.field_spec("mode").map(FormFieldSpec::label),
        Some("~M~ode")
    );
    assert_eq!(
        schema.action_spec("save").map(FormActionSpec::role_value),
        Some(ButtonRole::Default)
    );
    assert_eq!(
        schema.state_schema().collect::<Vec<_>>(),
        vec![
            FormStateField::new("name", "~N~ame", FormStateType::String, true),
            FormStateField::new("mode", "~M~ode", FormStateType::Usize, false),
        ]
    );
    assert_eq!(
        schema.action_schema().collect::<Vec<_>>(),
        vec![
            FormActionBinding::new("save", "~S~ave", ButtonRole::Default, None, None),
            FormActionBinding::new("cancel", "~C~ancel", ButtonRole::Cancel, None, None),
        ]
    );
}

#[test]
fn form_spec_schema_validates_form_state_values() {
    let spec = crate::form_spec! {
        title: "Settings",
        fields: {
            text name: "~N~ame" = "Ada", required, max_len(5);
            integer age: "~A~ge" = 37, range(0, 120);
            checkbox logs: "~L~ogs" = false;
            select mode: "~M~ode" = ["Auto", "Manual"], selected(1);
        },
    };
    let valid = FormState::from_pairs([
        ("name", "Grace"),
        ("age", "48"),
        ("logs", "true"),
        ("mode", "1"),
    ]);
    assert!(spec.validate_state(&valid).is_ok());
    assert!(spec.schema().validate_state(&valid).is_ok());
    assert!(
        spec.field_spec("age")
            .unwrap()
            .validate_state_value(&valid)
            .is_ok()
    );
    assert!(
        spec.field_spec("mode")
            .unwrap()
            .control()
            .validate_state_value("mode", "0")
            .is_ok()
    );

    let optional_missing = FormState::from_pairs([("name", "Ada")]);
    assert!(spec.validate_state(&optional_missing).is_ok());

    let missing_required = FormState::new();
    assert_eq!(
        spec.validate_state(&missing_required)
            .unwrap_err()
            .message(),
        "missing form value `name`"
    );

    let empty_required = FormState::from_pairs([("name", "")]);
    assert!(
        spec.validate_state(&empty_required)
            .unwrap_err()
            .message()
            .contains("required value is empty")
    );

    let too_long = FormState::from_pairs([("name", "Longer"), ("age", "48")]);
    assert!(
        spec.validate_state(&too_long)
            .unwrap_err()
            .message()
            .contains("exceeds maximum 5")
    );

    let bad_integer = FormState::from_pairs([("name", "Ada"), ("age", "old")]);
    assert!(
        spec.validate_state(&bad_integer)
            .unwrap_err()
            .message()
            .contains("invalid digit")
    );

    let out_of_range = FormState::from_pairs([("name", "Ada"), ("age", "121")]);
    assert!(
        spec.validate_state(&out_of_range)
            .unwrap_err()
            .message()
            .contains("expected integer in range 0..=120")
    );

    let bad_bool = FormState::from_pairs([("name", "Ada"), ("logs", "yes")]);
    assert!(
        spec.validate_state(&bad_bool)
            .unwrap_err()
            .message()
            .contains("expected true or false")
    );

    let bad_selection = FormState::from_pairs([("name", "Ada"), ("mode", "2")]);
    assert!(
        spec.validate_state(&bad_selection)
            .unwrap_err()
            .message()
            .contains("selected index 2 is out of range")
    );
}

#[test]
fn form_spec_exposes_layout_and_runtime_hints() {
    let width = AxisSizePolicy::new(AxisSizeTarget::Cells(40));
    let height = AxisSizePolicy::new(AxisSizeTarget::Cells(12));
    let spec = crate::form_spec! {
        title: "Settings",
        state: SettingsState,
        id: WidgetId::new(901),
        width: width,
        height: height,
        help_ctx: 77,
        label_width: 11,
        input_width: 18,
        fields: {
            text name: "~N~ame" = "Ada";
        },
    };

    assert_eq!(spec.id_value(), Some(WidgetId::new(901)));
    assert_eq!(spec.id_hint(), Some(WidgetId::new(901)));
    assert_eq!(spec.width_policy_value(), Some(width));
    assert_eq!(spec.height_policy_value(), Some(height));
    assert_eq!(spec.help_context(), 77);
    assert_eq!(spec.label_width_value(), Some(11));
    assert_eq!(spec.label_width_hint(), Some(11));
    assert_eq!(spec.input_width_value(), Some(18));
    assert_eq!(spec.input_width_hint(), Some(18));

    let defaults = form_spec("Defaults");
    assert_eq!(defaults.id_value(), None);
    assert_eq!(defaults.id_hint(), None);
    assert_eq!(defaults.width_policy_value(), None);
    assert_eq!(defaults.height_policy_value(), None);
    assert_eq!(defaults.help_context(), HC_NO_CONTEXT);
    assert_eq!(defaults.label_width_value(), None);
    assert_eq!(defaults.label_width_hint(), None);
    assert_eq!(defaults.input_width_value(), None);
    assert_eq!(defaults.input_width_hint(), None);
}

#[test]
fn form_spec_action_bindings_describe_semantic_actions() {
    let spec = crate::form_spec! {
        title: "Settings",
        fields: {
            text name: "~N~ame" = "Ada";
        },
        actions: {
            default save: "~S~ave";
            action preview: "~P~review", command(CM_HELP), width(12);
            cancel cancel: "~C~ancel";
            button "~H~elp";
        },
    };

    assert_eq!(
        spec.action_bindings().collect::<Vec<_>>(),
        vec![
            ("save", "~S~ave", ButtonRole::Default),
            ("preview", "~P~review", ButtonRole::Normal),
            ("cancel", "~C~ancel", ButtonRole::Cancel),
        ]
    );
    assert_eq!(
        spec.action_schema().collect::<Vec<_>>(),
        vec![
            FormActionBinding::new("save", "~S~ave", ButtonRole::Default, None, None),
            FormActionBinding::new(
                "preview",
                "~P~review",
                ButtonRole::Normal,
                Some(CM_HELP),
                Some(12),
            ),
            FormActionBinding::new("cancel", "~C~ancel", ButtonRole::Cancel, None, None),
        ]
    );
    let preview = spec.action_spec("preview").expect("preview action exists");
    assert_eq!(preview.command_value(), Some(CM_HELP));
    assert_eq!(preview.command_hint(), Some(CM_HELP));
    assert_eq!(preview.width_value(), Some(12));
    assert_eq!(preview.width_hint(), Some(12));
    let preview_binding = preview
        .action_binding()
        .expect("preview action is semantically keyed");
    assert_eq!(preview_binding.key(), "preview");
    assert_eq!(preview_binding.label(), "~P~review");
    assert_eq!(preview_binding.role(), ButtonRole::Normal);
    assert_eq!(preview_binding.command_hint(), Some(CM_HELP));
    assert_eq!(preview_binding.width_hint(), Some(12));
    assert!(spec.action_specs()[3].action_binding().is_none());
}

#[test]
fn form_spec_keyed_lookup_inspects_data_layer() {
    let spec = crate::form_spec! {
        title: "Settings",
        fields: {
            text name: "~N~ame" = "Ada";
            checkbox logs: "~L~ogs" = true;
        },
        actions: {
            default save: "~S~ave";
            button "~H~elp";
        },
    };

    assert_eq!(
        spec.field_spec("logs").map(FormFieldSpec::state_type),
        Some(FormStateType::Bool)
    );
    assert_eq!(
        spec.field_spec("name").map(FormFieldSpec::initial_value),
        Some("Ada".to_string())
    );
    assert_eq!(
        spec.action_spec("save").map(FormActionSpec::role_value),
        Some(ButtonRole::Default)
    );
    assert!(spec.field_spec("missing").is_none());
    assert!(spec.action_spec("missing").is_none());
    assert!(spec.action_spec("Help").is_none());
}

#[test]
fn bound_form_spec_initial_state_reflects_bound_values() {
    let spec = form_spec("Settings").fields([
        FormFieldSpec::text("name", "~N~ame", "Ada"),
        FormFieldSpec::integer("age", "~A~ge", 37),
        FormFieldSpec::checkbox("logs", "~L~ogs", false),
        FormFieldSpec::select("theme", "~T~heme", ["Light", "Dark"])
            .with_control(FormControlSpec::select(["Light", "Dark"]).selected(1)),
    ]);
    let mut state = FormState::new();
    state.set("name", "Grace");
    state.set_i64("age", 48);
    state.set_bool("logs", true);
    state.set_usize("theme", 0);

    let bound = spec.clone().bind(&state);
    let initial = spec.initial_state();
    let bound_initial = bound.initial_state();

    assert_eq!(initial.require_string("name").expect("name exists"), "Ada");
    assert_eq!(initial.require_i64("age").expect("age parses"), 37);
    assert!(!initial.require_bool("logs").expect("logs parses"));
    assert_eq!(initial.require_usize("theme").expect("theme parses"), 1);
    assert_eq!(
        bound_initial.require_string("name").expect("name exists"),
        "Grace"
    );
    assert_eq!(bound_initial.require_i64("age").expect("age parses"), 48);
    assert!(bound_initial.require_bool("logs").expect("logs parses"));
    assert_eq!(
        bound_initial.require_usize("theme").expect("theme parses"),
        0
    );
}

#[test]
fn form_spec_bind_keeps_defaults_for_missing_or_unparseable_values() {
    let state = FormState::from_pairs([("age", "not-a-number"), ("theme", "also-nope")]);
    let spec = form_spec("Settings")
        .fields([
            FormFieldSpec::integer("age", "~A~ge", 37),
            FormFieldSpec::select("theme", "~T~heme", ["Light", "Dark"])
                .with_control(FormControlSpec::select(["Light", "Dark"]).selected(1)),
        ])
        .bind(&state);
    let form = spec.build().expect("bound spec builds");
    let mut root = Root::new(Rect::new(0, 0, 70, 20));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
}

#[test]
fn form_spec_bind_checked_validates_state_before_binding() {
    let spec = crate::form_spec! {
        title: "Settings",
        fields: {
            text name: "~N~ame" = "Ada", required, max_len(5);
            integer age: "~A~ge" = 37, range(0, 120);
            checkbox logs: "~L~ogs" = false;
            select mode: "~M~ode" = ["Auto", "Manual"], selected(1);
        },
    };

    let valid = FormState::from_pairs([
        ("name", "Grace"),
        ("age", "48"),
        ("logs", "true"),
        ("mode", "0"),
    ]);
    let bound = spec
        .clone()
        .bind_checked(&valid)
        .expect("valid state binds");
    let initial = bound.initial_state();
    assert_eq!(
        initial.require_string("name").expect("name exists"),
        "Grace"
    );
    assert_eq!(initial.require_i64("age").expect("age parses"), 48);
    assert!(initial.require_bool("logs").expect("logs parses"));
    assert_eq!(initial.require_usize("mode").expect("mode parses"), 0);

    let invalid_age = FormState::from_pairs([("name", "Ada"), ("age", "old")]);
    assert!(
        spec.clone()
            .bind_checked(&invalid_age)
            .unwrap_err()
            .message()
            .contains("invalid digit")
    );

    let missing_required = FormState::new();
    assert_eq!(
        spec.clone()
            .bind_checked(&missing_required)
            .unwrap_err()
            .message(),
        "missing form value `name`"
    );

    assert_eq!(
        spec.field_spec("age")
            .unwrap()
            .clone()
            .bind_checked(&invalid_age)
            .unwrap_err()
            .message(),
        "invalid form value for `age`: invalid digit found in string"
    );

    let tolerant = spec.bind(&invalid_age);
    assert_eq!(
        tolerant
            .initial_state()
            .require_i64("age")
            .expect("age parses"),
        37
    );
}

#[test]
fn form_spec_validation_rejects_ambiguous_source_data() {
    let duplicate = form_spec("Bad").fields([
        FormFieldSpec::text("name", "~N~ame", "Ada"),
        FormFieldSpec::text("name", "~O~ther", "Grace"),
    ]);
    assert_eq!(
        duplicate.validate(),
        Err(FormSpecError::DuplicateFieldKey {
            key: "name".to_string()
        })
    );

    let empty_items = form_spec("Bad").field(FormFieldSpec::select(
        "theme",
        "~T~heme",
        Vec::<&str>::new(),
    ));
    assert_eq!(
        empty_items.validate(),
        Err(FormSpecError::EmptyChoiceItems {
            key: "theme".to_string()
        })
    );

    let bad_selection = form_spec("Bad").field(FormFieldSpec::new(
        "theme",
        "~T~heme",
        FormControlSpec::choice(["Light"]).selected(4),
    ));
    assert_eq!(
        bad_selection.validate(),
        Err(FormSpecError::SelectedIndexOutOfRange {
            key: "theme".to_string(),
            selected: 4,
            len: 1
        })
    );

    let bad_range = form_spec("Bad").field(FormFieldSpec::new(
        "age",
        "~A~ge",
        FormControlSpec::integer(37).range(120, 0),
    ));
    assert_eq!(
        bad_range.validate(),
        Err(FormSpecError::InvalidIntegerRange {
            key: "age".to_string(),
            min: 120,
            max: 0
        })
    );

    let duplicate_action = form_spec("Bad").actions([
        FormActionSpec::action("apply", "~A~pply"),
        FormActionSpec::action("apply", "~O~ther"),
    ]);
    assert_eq!(
        duplicate_action.validate(),
        Err(FormSpecError::DuplicateActionKey {
            key: "apply".to_string()
        })
    );
}

#[test]
fn form_spec_macro_builds_validated_form_specs() {
    let spec = crate::form_spec! {
        title: "Settings",
        state: SettingsState,
        id: WidgetId::new(647),
        input_width: 18,
        fields: {
            text name: "~N~ame" = "Ada", required, max_len(40);
            integer age: "~A~ge" = 37, range(0, 120), width(6);
            checkbox logs: "~L~ogs" = true;
            choice theme: "~T~heme" = ["Light", "Dark"], selected(1);
            select mode: "~M~ode" = ["Auto", "Manual", "System"], selected(2);
        },
        actions: {
            default apply: "~A~pply";
            action preview: "~P~review";
            cancel cancel: "~C~ancel";
        },
    };

    assert!(spec.validate().is_ok());
    assert_eq!(spec.title(), "Settings");
    assert_eq!(spec.state_name(), Some("SettingsState"));
    assert_eq!(spec.field_specs().len(), 5);
    assert_eq!(spec.field_specs()[0].key(), "name");
    assert_eq!(spec.action_specs().len(), 3);
    assert_eq!(spec.action_specs()[1].action_key(), Some("preview"));

    let form = spec.build().expect("macro spec builds");
    let mut root = Root::new(Rect::new(0, 0, 74, 28));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    assert_eq!(values.get_usize("mode").expect("mode parses"), Some(2));
    assert_eq!(
        form.action("apply").map(FormAction::role),
        Some(ButtonRole::Default)
    );
    assert!(form.action("preview").is_some());
    assert_eq!(
        form.action("cancel").map(FormAction::command),
        Some(CM_CANCEL)
    );
}

#[test]
fn form_spec_macro_output_uses_regular_spec_validation() {
    let spec = crate::form_spec! {
        title: "Bad",
        fields: {
            select theme: "~T~heme" = ["Light"], selected(2);
        },
    };

    assert_eq!(
        spec.validate(),
        Err(FormSpecError::SelectedIndexOutOfRange {
            key: "theme".to_string(),
            selected: 2,
            len: 1
        })
    );
}

#[test]
fn ui_component_spec_wraps_named_ui_roots() {
    let component = component("ProfileView")
        .property(UiPropertySpec::string("name").default_string("Ada"))
        .property(UiPropertySpec::bool("logs").default_bool(true))
        .text(UiTextSpec::new("Edit profile data"))
        .form(
            form_spec("Profile")
                .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                .action(FormActionSpec::action("save", "~S~ave").default()),
        );
    let schema = component.schema();

    assert_eq!(component.name(), "ProfileView");
    assert_eq!(schema.name(), "ProfileView");
    assert_eq!(schema.len(), 2);
    assert_eq!(
        schema
            .property_schema()
            .map(|property| {
                (
                    property.index(),
                    property.name(),
                    property.state_type(),
                    property.default_value(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            (0, "name", FormStateType::String, Some("Ada")),
            (1, "logs", FormStateType::Bool, Some("true")),
        ]
    );
    assert_eq!(
        schema
            .property("name")
            .expect("name property exists")
            .state_type(),
        FormStateType::String
    );
    let defaults = component.initial_state();
    assert_eq!(defaults.get("name"), Some("Ada"));
    assert_eq!(defaults.get_bool("logs"), Some(true));
    assert_eq!(
        schema
            .node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Text), (1, UiNodeKind::Form)]
    );
    assert_eq!(
        schema
            .state_schema()
            .map(|field| (field.form_title(), field.key()))
            .collect::<Vec<_>>(),
        vec![("Profile", "name")]
    );
    assert_eq!(
        schema
            .action_schema()
            .map(|action| (action.form_title(), action.key()))
            .collect::<Vec<_>>(),
        vec![("Profile", "save")]
    );

    let widgets = component.build().expect("component UI builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::StaticText(_)));
    assert!(matches!(widgets[1], WidgetNode::Dialog(_)));
}

#[test]
fn ui_component_instances_are_schema_nodes_until_expanded() {
    let instance = component_instance("ProfileView")
        .property(UiPropertyAssignmentSpec::string("name", "Ada"))
        .property(UiPropertyAssignmentSpec::bool("logs", true))
        .property(UiPropertyAssignmentSpec::usize("theme", 2));
    let ui = ui().component(instance.clone());
    let schema = ui.schema();

    assert_eq!(ui.node_specs()[0].kind(), UiNodeKind::Component);
    assert_eq!(ui.node_specs()[0].component_spec(), Some(&instance));
    let component = schema.component_schema(0).expect("component node exists");
    assert_eq!(component.name(), "ProfileView");
    assert_eq!(
        component
            .property_schema()
            .map(|property| (property.index(), property.name(), property.value_kind()))
            .collect::<Vec<_>>(),
        vec![
            (0, "name", UiPropertyValueKind::String),
            (1, "logs", UiPropertyValueKind::Bool),
            (2, "theme", UiPropertyValueKind::Integer),
        ]
    );
    assert_eq!(component.property("name").unwrap().value_text(), "Ada");
    let values = instance.property_values();
    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(2));
    assert!(ui.validate().is_ok());
    assert_eq!(ui.state_schema().collect::<Vec<_>>(), Vec::new());
    assert_eq!(ui.action_schema().collect::<Vec<_>>(), Vec::new());
    assert_eq!(
        ui.build().unwrap_err(),
        UiSpecError::UnresolvedComponent {
            index: 0,
            name: "ProfileView".to_string()
        }
    );
}

#[test]
fn ui_component_instances_record_optional_binding_scopes() {
    let instance = component_instance("ProfileView")
        .key("profile")
        .property(UiPropertyAssignmentSpec::string("name", "Ada"));
    let ui = ui().component(instance.clone());
    let schema = ui.schema();
    let component = schema.component_schema(0).expect("component node exists");

    assert_eq!(instance.binding_scope(), Some("profile"));
    assert_eq!(component.name(), "ProfileView");
    assert_eq!(component.binding_scope(), Some("profile"));
    assert_eq!(
        component.property("name").unwrap().value_text(),
        "Ada",
        "scope is not treated as a component property"
    );
    assert_eq!(
        component_instance("ProfileView").validate(),
        Ok(()),
        "unscoped component instances stay valid"
    );
    assert_eq!(
        component_instance("ProfileView").key("").validate(),
        Err(UiComponentInstanceError::EmptyBindingScope)
    );
    assert_eq!(
        component_instance("ProfileView")
            .key("profile.name")
            .validate(),
        Err(UiComponentInstanceError::InvalidBindingScope {
            scope: "profile.name".to_string()
        })
    );
}

#[test]
fn ui_component_instances_reject_duplicate_assignments() {
    let ui = ui().component(
        component_instance("ProfileView")
            .property(UiPropertyAssignmentSpec::string("name", "Ada"))
            .property(UiPropertyAssignmentSpec::string("name", "Grace")),
    );

    assert_eq!(
        ui.validate(),
        Err(UiSpecError::InvalidComponent {
            index: 0,
            source: UiComponentInstanceError::DuplicateProperty {
                name: "name".to_string()
            }
        })
    );
}

#[test]
fn component_registry_expands_instances_with_property_bindings() {
    let profile = component("ProfileView")
        .property(UiPropertySpec::string("name").default_string("Ada"))
        .property(UiPropertySpec::bool("logs").default_bool(false))
        .window(
            UiWindowSpec::new("Profile").size(60, 18).form(
                form_spec("Details")
                    .field(FormFieldSpec::text("name", "~N~ame", ""))
                    .field(FormFieldSpec::checkbox("logs", "~L~ogs", false)),
            ),
        );
    let registry = UiComponentRegistry::from_components([profile]).expect("registry builds");
    let spec = ui().component(
        component_instance("ProfileView")
            .property(UiPropertyAssignmentSpec::string("name", "Grace"))
            .property(UiPropertyAssignmentSpec::bool("logs", true)),
    );

    let expanded = spec
        .expand_components(&registry)
        .expect("component instance expands");

    assert_eq!(expanded.len(), 1);
    assert_eq!(expanded.node_specs()[0].kind(), UiNodeKind::Window);
    assert_eq!(
        expanded
            .state_schema()
            .map(|field| (field.node_kind(), field.form_title(), field.key()))
            .collect::<Vec<_>>(),
        vec![
            (UiNodeKind::Window, "Details", "name"),
            (UiNodeKind::Window, "Details", "logs"),
        ]
    );
    let mut root = Root::new(Rect::new(0, 0, 70, 22));
    expanded
        .build_into_root(&mut root)
        .expect("expanded component UI builds");
    let text = rendered_text(&root);
    assert!(text.contains("Profile"));
    assert!(text.contains("Grace"));
    assert!(text.contains("Logs"));
}

#[test]
fn component_registry_scopes_repeated_instance_fields_and_actions() {
    let profile = component("ProfileEditor")
        .property(UiPropertySpec::string("name").default_string("Ada"))
        .form(
            form_spec("Profile")
                .field(FormFieldSpec::text("name", "~N~ame", ""))
                .action(FormActionSpec::action("save", "~S~ave").default()),
        );
    let registry = UiComponentRegistry::from_components([profile]).expect("registry builds");
    let spec = ui()
        .component(
            component_instance("ProfileEditor")
                .key("profile")
                .property(UiPropertyAssignmentSpec::string("name", "Grace")),
        )
        .component(
            component_instance("ProfileEditor")
                .key("billing")
                .property(UiPropertyAssignmentSpec::string("name", "Ada")),
        );

    let expanded = spec
        .expand_components(&registry)
        .expect("component instances expand");

    assert_eq!(
        expanded
            .state_schema()
            .map(|field| field.key().to_string())
            .collect::<Vec<_>>(),
        vec!["profile.name", "billing.name"]
    );
    assert_eq!(
        expanded
            .action_schema()
            .map(|action| action.key().to_string())
            .collect::<Vec<_>>(),
        vec!["profile.save", "billing.save"]
    );

    let result = expanded.build_tracked().expect("tracked UI builds");
    let (widgets, mounted) = result.into_parts();
    let profile_save = mounted
        .action("profile.save")
        .expect("profile save action")
        .clone();
    let billing_save = mounted
        .action("billing.save")
        .expect("billing save action")
        .clone();

    assert!(mounted.field("profile.name").is_some());
    assert!(mounted.field("billing.name").is_some());
    assert_ne!(profile_save.command(), billing_save.command());
    assert_eq!(
        mounted
            .action_for_command(profile_save.command())
            .map(MountedUiAction::key),
        Some("profile.save")
    );
    assert_eq!(
        mounted
            .action_for_command(billing_save.command())
            .map(MountedUiAction::key),
        Some("billing.save")
    );

    let mut root = Root::new(Rect::new(0, 0, 70, 22));
    for widget in widgets {
        root.push_child(widget);
    }
    let state = mounted.read_state(&root);
    assert_eq!(state.get("profile.name"), Some("Grace"));
    assert_eq!(state.get("billing.name"), Some("Ada"));
    assert_eq!(
        mounted
            .action_result_for_command(profile_save.command(), &root)
            .expect("profile action result")
            .state()
            .get("profile.name"),
        Some("Grace")
    );
}

#[test]
fn component_registry_composes_nested_binding_scopes() {
    let credentials = component("Credentials").form(
        form_spec("Credentials")
            .field(FormFieldSpec::text("user", "~U~ser", "root"))
            .action(FormActionSpec::action("reset", "~R~eset")),
    );
    let settings = component("Settings").component(component_instance("Credentials").key("auth"));
    let profile = component("Profile").component(component_instance("Credentials"));
    let registry =
        UiComponentRegistry::from_components([credentials, settings, profile]).expect("registry");
    let spec = ui()
        .component(component_instance("Settings").key("settings"))
        .component(component_instance("Profile").key("profile"));

    let expanded = spec
        .expand_components(&registry)
        .expect("nested component instances expand");

    assert_eq!(
        expanded
            .state_schema()
            .map(|field| field.key().to_string())
            .collect::<Vec<_>>(),
        vec!["settings.auth.user", "profile.user"]
    );
    assert_eq!(
        expanded
            .action_schema()
            .map(|action| action.key().to_string())
            .collect::<Vec<_>>(),
        vec!["settings.auth.reset", "profile.reset"]
    );
}

#[test]
fn tracked_ui_rejects_duplicate_scoped_bindings() {
    let field_component = component("FieldOnly")
        .form(form_spec("Field").field(FormFieldSpec::text("name", "~N~ame", "Ada")));
    let action_component = component("ActionOnly")
        .form(form_spec("Action").action(FormActionSpec::action("save", "~S~ave")));

    let field_registry =
        UiComponentRegistry::from_components([field_component]).expect("registry builds");
    let duplicate_fields = ui()
        .component(component_instance("FieldOnly").key("profile"))
        .component(component_instance("FieldOnly").key("profile"))
        .expand_components(&field_registry)
        .expect("duplicate field UI expands");

    assert!(matches!(
        duplicate_fields.build_tracked(),
        Err(UiSpecError::InvalidRuntimeBindings {
            source: MountedUiError::DuplicateFieldKey { .. }
        })
    ));

    let action_registry =
        UiComponentRegistry::from_components([action_component]).expect("registry builds");
    let duplicate_actions = ui()
        .component(component_instance("ActionOnly").key("profile"))
        .component(component_instance("ActionOnly").key("profile"))
        .expand_components(&action_registry)
        .expect("duplicate action UI expands");

    assert!(matches!(
        duplicate_actions.build_tracked(),
        Err(UiSpecError::InvalidRuntimeBindings {
            source: MountedUiError::DuplicateActionKey { .. }
        })
    ));
}

#[test]
fn component_registry_expands_nested_instances() {
    let inner = component("Inner").text(UiTextSpec::new("Nested body"));
    let outer = component("Outer").component(component_instance("Inner"));
    let registry = UiComponentRegistry::from_components([inner, outer]).expect("registry builds");
    let spec = ui().window(
        UiWindowSpec::new("Workspace")
            .size(60, 18)
            .component(component_instance("Outer")),
    );

    let expanded = spec
        .expand_components(&registry)
        .expect("nested component expands");

    let window = expanded.node_specs()[0]
        .window_spec()
        .expect("expanded root is a window");
    assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Text);
    let mut root = Root::new(Rect::new(0, 0, 70, 22));
    expanded
        .build_into_root(&mut root)
        .expect("expanded nested component UI builds");
    assert!(rendered_text(&root).contains("Nested body"));
}

#[test]
fn component_child_projection_model_and_schema_are_explicit() {
    let instance = component_instance("Wrapper")
        .property(UiPropertyAssignmentSpec::string("title", "Account"))
        .nodes([
            UiNodeSpec::text(UiTextSpec::new("First")),
            UiNodeSpec::form(form_spec("Body")),
        ]);
    let schema = instance.schema();

    assert_eq!(
        instance
            .node_specs()
            .iter()
            .map(UiNodeSpec::kind)
            .collect::<Vec<_>>(),
        vec![UiNodeKind::Text, UiNodeKind::Form]
    );
    assert_eq!(
        schema
            .node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Text), (1, UiNodeKind::Form)]
    );
    assert_eq!(schema.property_assignments().len(), 1);

    let wrapper = component("Wrapper").column(
        column()
            .text(UiTextSpec::new("Before"))
            .node(children_slot())
            .text(UiTextSpec::new("After")),
    );
    assert_eq!(children_slot().kind(), UiNodeKind::ChildrenSlot);
    assert!(wrapper.validate().is_ok());
    let layout = wrapper
        .node_schema()
        .next()
        .and_then(|node| node.layout_schema())
        .expect("wrapper layout");
    assert_eq!(
        layout
            .node_schema()
            .map(|node| node.kind())
            .collect::<Vec<_>>(),
        vec![UiNodeKind::Text, UiNodeKind::ChildrenSlot, UiNodeKind::Text]
    );
    assert_eq!(
        ui().node(children_slot()).validate(),
        Err(UiSpecError::UnresolvedChildrenSlot { index: 0 })
    );
}

#[test]
fn text_component_children_project_in_order_and_empty_slots_disappear() {
    let document = parse_ui_document(
        r#"
            component Wrapper {
                property string title = "Default";
                column {
                    text "Before";
                    @children
                    text "After";
                }
            }
            ui {
                component panel: Wrapper {
                    title: "Account";
                    text "First";
                    form "Body" {
                        text name: "~N~ame" = "Ada";
                    }
                }
                component Wrapper {
                    title: "Empty";
                }
            }
            "#,
    )
    .expect("container component document parses");

    let authored = document
        .ui_spec()
        .schema()
        .component_schema(0)
        .expect("first wrapper instance");
    assert_eq!(authored.binding_scope(), Some("panel"));
    assert_eq!(authored.property("title").unwrap().value_text(), "Account");
    assert_eq!(
        authored
            .node_schema()
            .map(|node| node.kind())
            .collect::<Vec<_>>(),
        vec![UiNodeKind::Text, UiNodeKind::Form]
    );

    let expanded = document.expand_ui().expect("children project");
    assert_eq!(expanded.len(), 2);
    let populated = expanded.node_specs()[0]
        .layout_spec()
        .expect("populated wrapper layout");
    assert_eq!(
        populated
            .node_specs()
            .iter()
            .map(UiNodeSpec::kind)
            .collect::<Vec<_>>(),
        vec![
            UiNodeKind::Text,
            UiNodeKind::Text,
            UiNodeKind::Form,
            UiNodeKind::Text
        ]
    );
    assert_eq!(
        populated.node_specs()[1].text_spec().unwrap().text(),
        "First"
    );
    let empty = expanded.node_specs()[1]
        .layout_spec()
        .expect("empty wrapper layout");
    assert_eq!(
        empty
            .node_specs()
            .iter()
            .map(UiNodeSpec::kind)
            .collect::<Vec<_>>(),
        vec![UiNodeKind::Text, UiNodeKind::Text]
    );
}

#[test]
fn projected_children_keep_caller_values_and_inherit_component_scope() {
    let wrapper = component("Wrapper")
        .property(UiPropertySpec::string("name").default_string("Template"))
        .form(form_spec("Template").field(FormFieldSpec::text("name", "~N~ame", "")))
        .node(children_slot());
    let nested = component("Nested").form(
        form_spec("Nested")
            .field(FormFieldSpec::text("value", "~V~alue", "nested"))
            .action(FormActionSpec::action("apply", "~A~pply")),
    );
    let registry =
        UiComponentRegistry::from_components([wrapper, nested]).expect("component registry");
    let spec = ui().component(
        component_instance("Wrapper")
            .key("panel")
            .node(UiNodeSpec::form(
                form_spec("Caller")
                    .field(FormFieldSpec::text("name", "~N~ame", "Caller"))
                    .action(FormActionSpec::action("save", "~S~ave")),
            ))
            .node(UiNodeSpec::component(
                component_instance("Nested").key("editor"),
            )),
    );

    let expanded = spec.expand_components(&registry).expect("wrapper expands");
    let forms = expanded
        .node_specs()
        .iter()
        .filter_map(UiNodeSpec::form_spec)
        .collect::<Vec<_>>();
    assert_eq!(forms[0].initial_state().get("panel.name"), Some("Template"));
    assert_eq!(forms[1].initial_state().get("panel.name"), Some("Caller"));
    assert_eq!(
        expanded
            .state_schema()
            .map(|field| field.key().to_string())
            .collect::<Vec<_>>(),
        vec!["panel.name", "panel.name", "panel.editor.value"]
    );
    assert_eq!(
        expanded
            .action_schema()
            .map(|action| action.key().to_string())
            .collect::<Vec<_>>(),
        vec!["panel.save", "panel.editor.apply"]
    );

    let mut app_state = FormState::new();
    app_state.set("panel.name", "Application");
    let rebound = expanded.bind(&app_state);
    let rebound_forms = rebound
        .node_specs()
        .iter()
        .filter_map(UiNodeSpec::form_spec)
        .collect::<Vec<_>>();
    assert_eq!(
        rebound_forms[1].initial_state().get("panel.name"),
        Some("Application")
    );
}

#[test]
fn component_children_forward_through_nested_container_slots() {
    let inner = component("Inner").column(
        column()
            .text(UiTextSpec::new("Inner before"))
            .node(children_slot())
            .text(UiTextSpec::new("Inner after")),
    );
    let outer = component("Outer").component(
        component_instance("Inner")
            .node(UiNodeSpec::text(UiTextSpec::new("Outer fixed")))
            .node(children_slot()),
    );
    let registry = UiComponentRegistry::from_components([inner, outer]).expect("registry");
    let expanded = ui()
        .component(
            component_instance("Outer").node(UiNodeSpec::text(UiTextSpec::new("Caller body"))),
        )
        .expand_components(&registry)
        .expect("forwarded projection expands");
    let layout = expanded.node_specs()[0]
        .layout_spec()
        .expect("inner layout remains");
    assert_eq!(
        layout
            .node_specs()
            .iter()
            .filter_map(UiNodeSpec::text_spec)
            .map(UiTextSpec::text)
            .collect::<Vec<_>>(),
        vec!["Inner before", "Outer fixed", "Caller body", "Inner after"]
    );
}

#[test]
fn projected_slot_can_live_inside_window_tabs_and_section() {
    let deep = component("Deep").window(UiWindowSpec::new("Shell").tabs(UiTabsSpec::new().page(
        UiTabPageSpec::new("Page").section(UiSectionSpec::new("Section").node(children_slot())),
    )));
    let registry = UiComponentRegistry::from_components([deep]).expect("registry");
    let expanded = ui()
        .component(
            component_instance("Deep")
                .node(UiNodeSpec::text(UiTextSpec::new("Deep caller content"))),
        )
        .expand_components(&registry)
        .expect("deep projection expands");

    let window = expanded.node_specs()[0].window_spec().expect("window");
    let tabs = window.node_specs()[0].tabs_spec().expect("tabs");
    let section = tabs.page_specs()[0].node_specs()[0]
        .section_spec()
        .expect("section");
    assert_eq!(
        section.node_specs()[0].text_spec().unwrap().text(),
        "Deep caller content"
    );
}

#[test]
fn projected_scoped_bindings_mount_and_reject_duplicates() {
    let wrapper = component("Wrapper").node(children_slot());
    let registry = UiComponentRegistry::from_components([wrapper]).expect("registry");
    let projected = ui()
        .component(
            component_instance("Wrapper")
                .key("panel")
                .node(UiNodeSpec::form(
                    form_spec("Body")
                        .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                        .action(FormActionSpec::action("save", "~S~ave")),
                )),
        )
        .expand_components(&registry)
        .expect("scoped projection expands");
    let result = projected.build_tracked().expect("projected bindings mount");
    let (_, mounted) = result.into_parts();
    assert!(mounted.field("panel.name").is_some());
    assert!(mounted.action("panel.save").is_some());

    let duplicates = ui()
        .component(component_instance("Wrapper").key("panel").nodes([
            UiNodeSpec::form(
                form_spec("First").field(FormFieldSpec::text("name", "~N~ame", "Ada")),
            ),
            UiNodeSpec::form(
                form_spec("Second").field(FormFieldSpec::text("name", "~N~ame", "Grace")),
            ),
        ]))
        .expand_components(&registry)
        .expect("duplicate projection expands before mounting");
    assert!(matches!(
        duplicates.build_tracked(),
        Err(UiSpecError::InvalidRuntimeBindings {
            source: MountedUiError::DuplicateFieldKey { .. }
        })
    ));
}

#[test]
fn finite_same_wrapper_nesting_is_not_a_definition_cycle() {
    let wrapper = component("Wrapper").column(
        column()
            .text(UiTextSpec::new("Frame"))
            .node(children_slot()),
    );
    let registry = UiComponentRegistry::from_components([wrapper]).expect("registry");
    let expanded = ui()
        .component(component_instance("Wrapper").node(UiNodeSpec::component(
            component_instance("Wrapper").node(UiNodeSpec::text(UiTextSpec::new("Nested body"))),
        )))
        .expand_components(&registry)
        .expect("finite wrapper nesting expands");

    let outer = expanded.node_specs()[0]
        .layout_spec()
        .expect("outer wrapper layout");
    let inner = outer.node_specs()[1]
        .layout_spec()
        .expect("inner wrapper layout");
    assert_eq!(
        inner.node_specs()[1].text_spec().unwrap().text(),
        "Nested body"
    );
}

#[test]
fn component_child_projection_rejects_invalid_slot_contracts() {
    let duplicate = component("Duplicate")
        .node(children_slot())
        .column(column().node(children_slot()));
    assert_eq!(
        duplicate.validate(),
        Err(UiSpecError::MultipleChildrenSlots { count: 2 })
    );

    let leaf_registry =
        UiComponentRegistry::from_components([component("Leaf").text(UiTextSpec::new("Leaf"))])
            .expect("leaf registry");
    assert_eq!(
        ui().component(
            component_instance("Leaf").node(UiNodeSpec::text(UiTextSpec::new("Unexpected")))
        )
        .expand_components(&leaf_registry),
        Err(UiComponentRegistryError::ComponentDoesNotAcceptChildren {
            component: "Leaf".to_string()
        })
    );

    let root_slot_error = parse_ui_spec("ui { @children }").expect_err("root slot is invalid");
    assert!(
        root_slot_error
            .message()
            .contains("only valid in a component template")
    );
    let duplicate_error =
        parse_component_spec("component Duplicate { @children column { @children } }")
            .expect_err("duplicate slots are invalid");
    assert!(duplicate_error.message().contains("declares 2 child slots"));

    let direct = component("Direct")
        .text(UiTextSpec::new("Fixed"))
        .node(children_slot());
    assert_eq!(
        direct.build().expect("empty direct slot disappears").len(),
        1
    );
}

#[test]
fn indirect_component_definition_cycles_remain_invalid() {
    let registry = UiComponentRegistry::from_components([
        component("A").component(component_instance("B")),
        component("B").component(component_instance("A")),
    ])
    .expect("definitions register before reachable cycle analysis");

    assert_eq!(
        ui().component(component_instance("A"))
            .expand_components(&registry),
        Err(UiComponentRegistryError::RecursiveComponent {
            name: "A".to_string()
        })
    );
}

#[test]
fn semantic_window_children_lower_sections_tabs_text_and_nested_windows() {
    let spec = ui().window(
        UiWindowSpec::new("Workspace")
            .id(WidgetId::new(9_000))
            .size(72, 36)
            .text(UiTextSpec::new("Intro paragraph"))
            .section(
                UiSectionSpec::new("Details")
                    .id(WidgetId::new(9_100))
                    .text(UiTextSpec::new("Section body"))
                    .form(
                        form_spec("Profile")
                            .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                            .action(FormActionSpec::action("save", "~S~ave").default()),
                    ),
            )
            .tabs(
                UiTabsSpec::new()
                    .id(WidgetId::new(9_200))
                    .page(
                        UiTabPageSpec::new("First")
                            .shortcut('f')
                            .text(UiTextSpec::new("First tab")),
                    )
                    .page(
                        UiTabPageSpec::new("Second")
                            .disabled(true)
                            .text(UiTextSpec::new("Second tab")),
                    ),
            )
            .window(
                UiWindowSpec::new("Nested")
                    .size(24, 6)
                    .text(UiTextSpec::new("Nested body")),
            ),
    );

    let widgets = spec.clone().build().expect("mixed semantic UI builds");
    assert_eq!(widgets.len(), 1);
    let WidgetNode::Window(window) = &widgets[0] else {
        panic!("root node should be a window");
    };
    assert_eq!(window.id(), WidgetId::new(9_000));

    let mut root = Root::new(Rect::new(0, 0, 90, 42));
    spec.build_into_root(&mut root)
        .expect("mixed semantic UI builds into root");
    let text = rendered_text(&root);
    assert!(text.contains("Workspace"));
    assert!(text.contains("Intro paragraph"));
    assert!(text.contains("Details"));
    assert!(text.contains("Section body"));
    assert!(text.contains("Name"));
    assert!(text.contains("Ada"));
    assert!(text.contains("First"));
    assert!(text.contains("First tab"));
    assert!(text.contains("Nested"));
    assert!(text.contains("Nested body"));
}

#[test]
fn semantic_lowering_reports_unresolved_components_inside_composed_children() {
    let tabbed = ui().tabs(
        UiTabsSpec::new()
            .page(UiTabPageSpec::new("Broken").component(component_instance("MissingInTab"))),
    );
    assert_eq!(
        tabbed.build().unwrap_err(),
        UiSpecError::InvalidTabs {
            index: 0,
            source: Box::new(UiSpecError::UnresolvedComponent {
                index: 0,
                name: "MissingInTab".to_string(),
            }),
        }
    );

    let windowed =
        ui().window(UiWindowSpec::new("Broken").size(40, 10).section(
            UiSectionSpec::new("Inner").component(component_instance("MissingInSection")),
        ));
    assert_eq!(
        windowed.build().unwrap_err(),
        UiSpecError::InvalidWindow {
            index: 0,
            source: Box::new(UiSpecError::UnresolvedComponent {
                index: 0,
                name: "MissingInSection".to_string(),
            }),
        }
    );

    let layout = ui().column(column().component(component_instance("MissingInLayout")));
    assert_eq!(
        layout.build().unwrap_err(),
        UiSpecError::InvalidLayout {
            index: 0,
            source: Box::new(UiSpecError::UnresolvedComponent {
                index: 0,
                name: "MissingInLayout".to_string(),
            }),
        }
    );
}

#[test]
fn component_registry_expands_instances_inside_layout_nodes() {
    let registry = UiComponentRegistry::from_components([
        component("Badge").text(UiTextSpec::new("Expanded badge")),
        component("Panel").column(
            column()
                .text(UiTextSpec::new("Before"))
                .component(component_instance("Badge")),
        ),
    ])
    .expect("registry builds");
    let spec = ui().component(component_instance("Panel"));
    let expanded = spec.expand_components(&registry).expect("layout expands");

    assert_eq!(expanded.node_specs()[0].kind(), UiNodeKind::Layout);
    let layout = expanded.node_specs()[0]
        .layout_spec()
        .expect("expanded node is layout");
    assert_eq!(
        layout
            .node_specs()
            .iter()
            .map(UiNodeSpec::kind)
            .collect::<Vec<_>>(),
        vec![UiNodeKind::Text, UiNodeKind::Text]
    );
    assert_eq!(
        layout.node_specs()[1]
            .text_spec()
            .expect("component became text")
            .text(),
        "Expanded badge"
    );
}

#[test]
fn component_registry_rejects_invalid_assignments() {
    let registry = UiComponentRegistry::from_components([component("ProfileView")
        .property(UiPropertySpec::bool("logs"))
        .text(UiTextSpec::new("Body"))])
    .expect("registry builds");
    let spec = ui().component(
        component_instance("ProfileView")
            .property(UiPropertyAssignmentSpec::string("logs", "true")),
    );

    assert_eq!(
        spec.expand_components(&registry),
        Err(UiComponentRegistryError::InvalidPropertyType {
            component: "ProfileView".to_string(),
            property: "logs".to_string(),
            expected: FormStateType::Bool,
            found: UiPropertyValueKind::String,
        })
    );

    let unknown = ui().component(
        component_instance("ProfileView").property(UiPropertyAssignmentSpec::bool("missing", true)),
    );
    assert_eq!(
        unknown.expand_components(&registry),
        Err(UiComponentRegistryError::UnknownProperty {
            component: "ProfileView".to_string(),
            property: "missing".to_string(),
        })
    );
}

#[test]
fn component_registry_rejects_bad_defaults_duplicate_names_and_bad_integer_values() {
    assert_eq!(
        UiComponentRegistry::from_components([component("Bad")
            .property(UiPropertySpec::bool("enabled").default("maybe"))
            .text(UiTextSpec::new("Body"))]),
        Err(UiComponentRegistryError::InvalidComponentPropertyDefault {
            component: "Bad".to_string(),
            property: "enabled".to_string(),
            expected: FormStateType::Bool,
            value: "maybe".to_string(),
        })
    );

    assert_eq!(
        UiComponentRegistry::from_components([
            component("Duplicate").text(UiTextSpec::new("One")),
            component("Duplicate").text(UiTextSpec::new("Two")),
        ]),
        Err(UiComponentRegistryError::DuplicateComponent {
            name: "Duplicate".to_string(),
        })
    );

    let registry = UiComponentRegistry::new()
        .with_component(
            component("Pager")
                .property(UiPropertySpec::usize("page").default_usize(0))
                .text(UiTextSpec::new("Page ${page}")),
        )
        .expect("registry builds");
    assert_eq!(registry.len(), 1);
    assert!(!registry.is_empty());
    assert_eq!(
        registry.component_names().collect::<Vec<_>>(),
        vec!["Pager"]
    );

    let spec = ui()
        .component(component_instance("Pager").property(UiPropertyAssignmentSpec::i64("page", -1)));
    assert_eq!(
        spec.expand_components(&registry),
        Err(UiComponentRegistryError::InvalidPropertyValue {
            component: "Pager".to_string(),
            property: "page".to_string(),
            expected: FormStateType::Usize,
            value: "-1".to_string(),
        })
    );
}

#[test]
fn ui_document_spec_expands_builds_and_reports_component_registry_errors() {
    let document =
        UiDocumentSpec::new(
            ui().component(
                component_instance("MessageView")
                    .property(UiPropertyAssignmentSpec::string("message", "Hello")),
            ),
        )
        .component(
            component("MessageView")
                .property(UiPropertySpec::string("message").default_string("Default"))
                .window(UiWindowSpec::new("Message").size(40, 8).form(
                    form_spec("Details").field(FormFieldSpec::text("message", "~M~essage", "")),
                )),
        );

    assert_eq!(document.len(), 1);
    assert!(!document.is_empty());
    assert!(document.component_spec("MessageView").is_some());
    let expanded = document.expand_ui().expect("document expands");
    assert_eq!(expanded.node_specs()[0].kind(), UiNodeKind::Window);

    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    document
        .build_into_root(&mut root)
        .expect("document builds into root");
    let text = rendered_text(&root);
    assert!(text.contains("Message"));
    assert!(text.contains("Hello"));

    let missing = UiDocumentSpec::new(ui().component(component_instance("Missing")));
    assert!(matches!(
        missing.build().unwrap_err(),
        UiDocumentError::ComponentRegistry(UiComponentRegistryError::MissingComponent { .. })
    ));
    assert_eq!(missing.into_ui_spec().len(), 1);
}

#[test]
fn component_accessors_checked_binding_and_errors_cover_edge_contracts() {
    let banner = UiComponentSpec::with_ui(
        "Banner",
        ui().text(UiTextSpec::new("Banner settings")).form(
            form_spec("Banner")
                .field(FormFieldSpec::text("title", "~T~itle", ""))
                .field(FormFieldSpec::integer("count", "~C~ount", 0)),
        ),
    )
    .properties([
        UiPropertySpec::string("title").default_string("Default"),
        UiPropertySpec::i64("count").default_i64(1),
    ]);
    let schema = banner.ui_schema();

    assert_eq!(banner.property_specs().len(), 2);
    assert_eq!(
        banner
            .property_spec("count")
            .map(UiPropertySpec::state_type),
        Some(FormStateType::I64)
    );
    assert_eq!(
        banner
            .node_specs()
            .iter()
            .map(UiNodeSpec::kind)
            .collect::<Vec<_>>(),
        vec![UiNodeKind::Text, UiNodeKind::Form]
    );
    assert_eq!(schema.len(), 2);
    assert_eq!(banner.clone().into_ui_spec().len(), 2);

    let mut state = FormState::new();
    state.set("title", "Grace");
    state.set_i64("count", 7);
    banner
        .validate_state(&state)
        .expect("component state validates");
    let bound = banner
        .clone()
        .bind_checked(&state)
        .expect("component binds checked state");
    let mut root = Root::new(Rect::new(0, 0, 40, 8));
    bound
        .build_into_root(&mut root)
        .expect("bound component builds into root");
    let text = rendered_text(&root);
    assert!(text.contains("Banner"));
    assert!(text.contains("Grace"));
    assert!(text.contains("7"));

    let string_value = UiPropertyValueSpec::string("42");
    assert_eq!(string_value.kind(), UiPropertyValueKind::String);
    assert_eq!(string_value.value(), "42");
    assert_eq!(string_value.as_i64(), Ok(None));
    assert_eq!(string_value.as_usize(), Ok(None));
    assert_eq!(string_value.as_bool(), None);
    assert_eq!(UiPropertyValueSpec::bool(false).as_bool(), Some(false));
    assert_eq!(UiPropertyValueSpec::i64(-5).as_i64(), Ok(Some(-5)));
    assert_eq!(UiPropertyValueSpec::usize(5).as_usize(), Ok(Some(5)));

    assert_eq!(
        component_instance("").validate(),
        Err(UiComponentInstanceError::EmptyComponentName)
    );
    assert_eq!(
        component_instance("Broken")
            .property(UiPropertyAssignmentSpec::string("", "value"))
            .validate(),
        Err(UiComponentInstanceError::EmptyPropertyName { index: 0 })
    );

    assert_eq!(
        UiComponentRegistry::from_components([component("")
            .property(UiPropertySpec::string("title"))
            .text(UiTextSpec::new("Body"))]),
        Err(UiComponentRegistryError::EmptyComponentName)
    );
    assert_eq!(
        UiComponentRegistry::from_components([component("Broken")
            .property(UiPropertySpec::string(""))
            .text(UiTextSpec::new("Body"))]),
        Err(UiComponentRegistryError::EmptyComponentProperty {
            component: "Broken".to_string(),
            index: 0,
        })
    );

    let invalid = UiComponentRegistryError::InvalidInstance {
        name: String::new(),
        source: UiComponentInstanceError::EmptyComponentName,
    };
    assert!(std::error::Error::source(&invalid).is_some());
    assert_eq!(
        invalid.to_string(),
        "invalid component instance ``: empty component name"
    );

    let document_error = UiDocumentError::Ui(UiSpecError::UnresolvedComponent {
        index: 3,
        name: "Missing".to_string(),
    });
    assert!(std::error::Error::source(&document_error).is_some());
    assert!(
        document_error
            .to_string()
            .contains("unresolved component node `Missing` at index 3")
    );
}

#[test]
fn component_registry_rejects_recursive_expansion() {
    let registry = UiComponentRegistry::from_components([
        component("Loop").component(component_instance("Loop"))
    ])
    .expect("registry builds");
    let spec = ui().component(component_instance("Loop"));

    assert_eq!(
        spec.expand_components(&registry),
        Err(UiComponentRegistryError::RecursiveComponent {
            name: "Loop".to_string()
        })
    );
}

#[test]
fn ui_document_parser_expands_and_builds_component_instances() {
    let document = parse_ui_document(
        r#"
            component ProfileView {
                property string name = "Ada";
                property bool logs = false;
                window "Profile" {
                    form "Details" {
                        text name: "~N~ame";
                        checkbox logs: "~L~ogs";
                    }
                }
            }

            ui {
                component ProfileView {
                    name: "Grace";
                    logs: true;
                }
            }
            "#,
    )
    .expect("document parses");

    assert_eq!(document.len(), 1);
    assert!(document.component_spec("ProfileView").is_some());
    assert_eq!(
        document.ui_spec().node_specs()[0].kind(),
        UiNodeKind::Component
    );
    let expanded = document.expand_ui().expect("document expands");
    assert_eq!(expanded.node_specs()[0].kind(), UiNodeKind::Window);

    let mut root = Root::new(Rect::new(0, 0, 70, 22));
    document
        .build_into_root(&mut root)
        .expect("document builds into root");
    let text = rendered_text(&root);
    assert!(text.contains("Profile"));
    assert!(text.contains("Grace"));
    assert!(text.contains("Logs"));
}

#[test]
fn load_ui_document_reads_and_parses_text_files() {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "fvision-load-ui-document-{}-{}.fvui",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock is after unix epoch")
            .as_nanos()
    ));
    std::fs::write(
        &path,
        r#"
            component MessageView {
                property string text = "Hello";
                text "Message";
                form "Message" {
                    text text: "~T~ext";
                }
            }
            ui {
                component MessageView {
                    text: "Loaded";
                }
            }
            "#,
    )
    .expect("test document file is written");

    let document = load_ui_document(&path).expect("document file loads");
    let _ = std::fs::remove_file(&path);

    assert_eq!(document.component_specs()[0].name(), "MessageView");
    assert_eq!(
        document
            .expand_ui()
            .expect("document expands")
            .node_specs()
            .iter()
            .map(UiNodeSpec::kind)
            .collect::<Vec<_>>(),
        vec![UiNodeKind::Text, UiNodeKind::Form]
    );
}

#[test]
fn ui_document_parser_rejects_duplicate_root_ui_blocks() {
    let error = parse_ui_document(
        r#"
            ui {
                text "One";
            }
            ui {
                text "Two";
            }
            "#,
    )
    .expect_err("duplicate root UI blocks are rejected");

    assert!(error.message().contains("duplicate root `ui` block"));
}

#[test]
fn ui_spec_macro_builds_validated_ui_specs() {
    let spec = crate::ui_spec! {
        form {
            title: "Profile",
            state: ProfileState,
            id: WidgetId::new(653),
            fields: {
                text name: "~N~ame" = "Ada", required, max_len(40);
                checkbox logs: "~L~ogs" = true;
            },
            actions: {
                default save: "~S~ave";
            },
        },
        form {
            title: "Preferences",
            fields: {
                select theme: "~T~heme" = ["Light", "Dark"], selected(1);
            },
            actions: {
                cancel close: "~C~lose";
            },
        }
    };

    assert!(spec.validate().is_ok());
    assert_eq!(spec.len(), 2);
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Form);
    assert_eq!(
        spec.node_specs()[0]
            .form_spec()
            .expect("first node is a form")
            .state_name(),
        Some("ProfileState")
    );
    assert_eq!(
        spec.state_schema()
            .map(|field| (field.node_index(), field.form_title(), field.key()))
            .collect::<Vec<_>>(),
        vec![
            (0, "Profile", "name"),
            (0, "Profile", "logs"),
            (1, "Preferences", "theme"),
        ]
    );
    assert_eq!(
        spec.action_schema()
            .map(|action| (action.node_index(), action.form_title(), action.key()))
            .collect::<Vec<_>>(),
        vec![(0, "Profile", "save"), (1, "Preferences", "close")]
    );

    let widgets = spec.build().expect("macro UI spec builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::Dialog(_)));
    assert!(matches!(widgets[1], WidgetNode::Dialog(_)));
}

#[test]
fn ui_spec_macro_builds_window_nodes_with_nested_forms() {
    let spec = crate::ui_spec! {
        window {
            title: "Workspace",
            id: WidgetId::new(656),
            width: AxisSizePolicy::new(AxisSizeTarget::Cells(64)),
            height: AxisSizePolicy::new(AxisSizeTarget::Cells(20)),
            nodes: {
                form {
                    title: "Profile",
                    fields: {
                        text name: "~N~ame" = "Ada", required;
                    },
                    actions: {
                        default save: "~S~ave";
                    },
                }
            }
        }
    };

    assert!(spec.validate().is_ok());
    assert_eq!(spec.len(), 1);
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Window);
    assert_eq!(
        spec.state_schema()
            .map(|field| {
                (
                    field.node_index(),
                    field.node_kind(),
                    field.form_title(),
                    field.key(),
                )
            })
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Window, "Profile", "name")]
    );
    assert_eq!(
        spec.action_schema()
            .map(|action| {
                (
                    action.node_index(),
                    action.node_kind(),
                    action.form_title(),
                    action.key(),
                )
            })
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Window, "Profile", "save")]
    );

    let widgets = spec.build().expect("macro window UI spec builds");
    assert_eq!(widgets.len(), 1);
    assert!(matches!(widgets[0], WidgetNode::Window(_)));
}

#[test]
fn ui_spec_macro_builds_text_nodes() {
    let spec = crate::ui_spec! {
        text "Welcome";
        window {
            title: "Workspace",
            nodes: {
                text "Edit the profile fields below.";
                form {
                    title: "Profile",
                    fields: {
                        text name: "~N~ame" = "Ada";
                    },
                }
            }
        }
    };

    assert!(spec.validate().is_ok());
    assert_eq!(
        spec.node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Text), (1, UiNodeKind::Window)]
    );
    assert_eq!(
        spec.schema()
            .text_schema(0)
            .expect("first node is text")
            .text(),
        "Welcome"
    );
    let window = spec.node_specs()[1]
        .window_spec()
        .expect("second node is a window");
    assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Text);
    assert_eq!(
        window.node_specs()[0]
            .text_spec()
            .expect("first window child is text")
            .text(),
        "Edit the profile fields below."
    );

    let widgets = spec.build().expect("macro UI text spec builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::StaticText(_)));
    assert!(matches!(widgets[1], WidgetNode::Window(_)));
}

#[test]
fn ui_spec_macro_builds_section_nodes() {
    let spec = crate::ui_spec! {
        section {
            title: "Profile",
            id: WidgetId::new(661),
            nodes: {
                text "Edit profile data";
                form {
                    title: "Details",
                    fields: {
                        text name: "~N~ame" = "Ada";
                    },
                }
            }
        }
        window {
            title: "Workspace",
            nodes: {
                section {
                    title: "Preferences",
                    nodes: {
                        form {
                            title: "Settings",
                            fields: {
                                checkbox logs: "~L~ogs" = true;
                            },
                        }
                    }
                }
            }
        }
    };

    assert!(spec.validate().is_ok());
    assert_eq!(
        spec.node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Section), (1, UiNodeKind::Window)]
    );
    let section = spec.schema().section_schema(0).expect("root section");
    assert_eq!(section.title(), "Profile");
    assert_eq!(section.id_hint(), Some(WidgetId::new(661)));
    assert_eq!(section.node_specs()[0].kind(), UiNodeKind::Text);

    let window = spec.node_specs()[1].window_spec().expect("window node");
    assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Section);

    let widgets = spec.build().expect("macro UI section spec builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::Window(_)));
    assert!(matches!(widgets[1], WidgetNode::Window(_)));
}

#[test]
fn ui_spec_macro_builds_tabs_nodes() {
    let spec = crate::ui_spec! {
        tabs {
            id: WidgetId::new(664),
            render_mode: TabRenderMode::Compact,
            pages: {
                page {
                    title: "~G~eneral",
                    shortcut: 'g',
                    nodes: {
                        text "Edit profile data";
                        form {
                            title: "Profile",
                            fields: {
                                text name: "~N~ame" = "Ada";
                            },
                        }
                    }
                }
                page {
                    title: "~A~dvanced",
                    disabled: true,
                    nodes: {
                        text "Not available";
                    }
                }
            }
        }
        window {
            title: "Workspace",
            nodes: {
                tabs {
                    pages: {
                        page {
                            title: "~O~ptions",
                            nodes: {
                                form {
                                    title: "Options",
                                    fields: {
                                        checkbox logs: "~L~ogs" = true;
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    };

    assert!(spec.validate().is_ok());
    assert_eq!(
        spec.node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Tabs), (1, UiNodeKind::Window)]
    );
    let tabs = spec.schema().tabs_schema(0).expect("root tabs");
    assert_eq!(tabs.id_hint(), Some(WidgetId::new(664)));
    assert_eq!(tabs.render_mode(), TabRenderMode::Compact);
    assert_eq!(
        tabs.page(0).expect("first page exists").title(),
        "~G~eneral"
    );

    let window = spec.node_specs()[1].window_spec().expect("window node");
    assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Tabs);

    let widgets = spec.build().expect("macro UI tabs spec builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::Tab(_)));
    assert!(matches!(widgets[1], WidgetNode::Window(_)));
}

#[test]
fn ui_spec_macro_builds_layout_nodes() {
    let spec = crate::ui_spec! {
        column {
            id: WidgetId::new(668),
            gap: 1,
            padding: UiPadding::all(1),
            align: UiLayoutAlignment::Stretch,
            nodes: {
                text "Top";
                row {
                    gap: 2,
                    nodes: {
                        text "Left";
                        text "Right";
                    }
                }
            }
        }
    };

    assert!(spec.validate().is_ok());
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Layout);
    let layout = spec.schema().layout_schema(0).expect("layout schema");
    assert_eq!(layout.id_hint(), Some(WidgetId::new(668)));
    assert_eq!(layout.direction(), UiLayoutDirection::Column);
    assert_eq!(layout.gap(), 1);
    assert_eq!(layout.padding(), UiPadding::all(1));
    assert_eq!(layout.node_specs()[1].kind(), UiNodeKind::Layout);

    let widgets = spec.build().expect("macro UI layout spec builds");
    assert_eq!(widgets.len(), 1);
    assert!(matches!(&widgets[0], WidgetNode::Window(window) if window.title() == "Layout"));
}

#[test]
fn ui_spec_macro_output_uses_regular_ui_validation() {
    let empty = crate::ui_spec! {};
    assert!(empty.is_empty());

    let spec = crate::ui_spec! {
        form {
            title: "Ok",
            fields: {
                text name: "~N~ame" = "Ada";
            },
        }
        form {
            title: "Bad",
            fields: {
                select theme: "~T~heme" = ["Light"], selected(2);
            },
        }
    };

    assert_eq!(
        spec.validate(),
        Err(UiSpecError::InvalidForm {
            index: 1,
            source: FormSpecError::SelectedIndexOutOfRange {
                key: "theme".to_string(),
                selected: 2,
                len: 1,
            }
        })
    );
}

#[test]
fn text_form_spec_parser_builds_validated_form_specs() {
    let spec = parse_form_spec(
        r#"
            // A deliberately small, form-only text DSL.
            form "Settings" {
                state: SettingsState;
                id: 649;
                input_width: 18;
                text name: "~N~ame" = "Ada", required, max_len: 40;
                integer age: "~A~ge" = 37, range: 0..120, width: 6;
                checkbox logs: "~L~ogs" = true;
                choice theme: "~T~heme" = ["Light", "Dark"], selected: 1;
                select mode: "~M~ode" = ["Auto", "Manual", "System"], selected: 2;
                default apply: "~A~pply";
                action preview: "~P~review";
                cancel cancel: "~C~ancel";
            }
            "#,
    )
    .expect("text spec parses");

    assert_eq!(spec.title(), "Settings");
    assert_eq!(spec.state_name(), Some("SettingsState"));
    assert_eq!(spec.field_specs().len(), 5);
    assert_eq!(spec.action_specs()[1].action_key(), Some("preview"));

    let form = spec.build().expect("text spec builds");
    let mut root = Root::new(Rect::new(0, 0, 74, 28));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    assert_eq!(values.get_usize("mode").expect("mode parses"), Some(2));
    assert_eq!(
        form.action("apply").map(FormAction::role),
        Some(ButtonRole::Default)
    );
    assert!(form.action("preview").is_some());
    assert_eq!(
        form.action("cancel").map(FormAction::command),
        Some(CM_CANCEL)
    );
}

#[test]
fn text_form_spec_parser_accepts_colonless_state_name() {
    let spec = parse_form_spec(
        r#"
            form "Profile" {
                state Profile;
                fields {
                    text name: "~N~ame";
                }
            }
            "#,
    )
    .expect("state-bearing text spec parses");

    assert_eq!(spec.state_name(), Some("Profile"));
    assert_eq!(
        spec.initial_state()
            .require_string("name")
            .expect("name exists"),
        ""
    );
}

#[test]
fn text_form_spec_parser_accepts_grouped_fields_and_actions() {
    let spec = parse_form_spec(
        r#"
            form "Settings" {
                input_width: 18;
                fields {
                    text name: "~N~ame" = "Ada", required;
                    integer age: "~A~ge" = 37, range: 0..120;
                    checkbox logs: "~L~ogs" = true;
                    select theme: "~T~heme" = ["Light", "Dark"], selected: 1;
                }
                actions {
                    default apply: "~A~pply";
                    action preview: "~P~review";
                    cancel cancel: "~C~ancel";
                }
            }
            "#,
    )
    .expect("grouped text spec parses");

    assert_eq!(spec.title(), "Settings");
    assert_eq!(spec.field_specs().len(), 4);
    assert_eq!(spec.field_specs()[0].key(), "name");
    assert_eq!(spec.action_specs().len(), 3);
    assert_eq!(spec.action_specs()[1].action_key(), Some("preview"));

    let form = spec.build().expect("grouped text spec builds");
    let mut root = Root::new(Rect::new(0, 0, 74, 26));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_i64("age").expect("age parses"), Some(37));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    assert_eq!(
        form.action("apply").map(FormAction::role),
        Some(ButtonRole::Default)
    );
}

#[test]
fn text_form_spec_parser_defaults_simple_fields_without_initial_values() {
    let spec = parse_form_spec(
        r#"
            form "Settings" {
                fields {
                    text name: "~N~ame", required;
                    integer age: "~A~ge", range: 0..120;
                    checkbox logs: "~L~ogs";
                }
            }
            "#,
    )
    .expect("defaulted simple fields parse");
    let form = spec.build().expect("defaulted spec builds");
    let mut root = Root::new(Rect::new(0, 0, 74, 22));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get("name"), Some(""));
    assert_eq!(values.get_i64("age").expect("age parses"), Some(0));
    assert_eq!(values.get_bool("logs"), Some(false));
}

#[test]
fn text_form_spec_parser_accepts_trailing_commas() {
    let spec = parse_form_spec(
        r#"
            form "Settings" {
                fields {
                    text name: "~N~ame" = "Ada", required, max_len: 40,;
                    select theme: "~T~heme" = ["Light", "Dark",], selected: 1,;
                }
                actions {
                    default apply: "~A~pply", width: 10,;
                    cancel cancel: "~C~ancel",;
                }
            }
            "#,
    )
    .expect("trailing commas parse");

    assert_eq!(spec.field_specs().len(), 2);
    assert_eq!(spec.action_specs().len(), 2);
    let form = spec.build().expect("trailing-comma spec builds");
    let mut root = Root::new(Rect::new(0, 0, 74, 22));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get("name"), Some("Ada"));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    assert_eq!(
        form.action("apply").map(FormAction::role),
        Some(ButtonRole::Default)
    );
}

#[test]
fn text_form_spec_parser_accepts_macro_style_option_arguments() {
    let spec = parse_form_spec(
        r#"
            form "Settings" {
                fields {
                    text name: "~N~ame" = "Ada", required, max_len(40), width(20);
                    integer age: "~A~ge" = 37, range(0, 120), width(6);
                    choice theme: "~T~heme" = ["Light", "Dark"], selected(1), height(2);
                    select mode: "~M~ode" = ["Auto", "Manual", "System"], selected(2), width(14);
                }
                actions {
                    default apply: "~A~pply", width(10);
                }
            }
            "#,
    )
    .expect("macro-style option arguments parse");

    let text = spec.field_spec("name").unwrap().control();
    assert!(text.required_value());
    assert_eq!(text.max_len_value(), Some(40));
    assert_eq!(text.width_value(), Some(20));

    let integer = spec.field_spec("age").unwrap().control();
    assert_eq!(integer.range_value(), Some((0, 120)));
    assert_eq!(integer.width_value(), Some(6));

    let choice = spec.field_spec("theme").unwrap().control();
    assert_eq!(choice.selected_value(), Some(1));
    assert_eq!(choice.height_value(), Some(2));

    let select = spec.field_spec("mode").unwrap().control();
    assert_eq!(select.selected_value(), Some(2));
    assert_eq!(select.width_value(), Some(14));

    assert_eq!(spec.action_spec("apply").unwrap().width_value(), Some(10));
}

#[test]
fn text_form_spec_parser_rejects_wrong_rows_inside_groups() {
    let error = parse_form_spec(
        r#"
            form "Bad" {
                fields {
                    default ok: "~O~K";
                }
            }
            "#,
    )
    .expect_err("action row is not a field");

    assert_eq!(error.line(), 4);
    assert!(error.message().contains("expected field kind"));
}

#[test]
fn text_form_spec_parser_uses_regular_spec_validation() {
    let error = parse_form_spec(
        r#"
            form "Bad" {
                select theme: "~T~heme" = ["Light"], selected: 2;
            }
            "#,
    )
    .expect_err("bad selected index is rejected");

    assert!(error.message().contains("invalid form specification"));
    assert!(error.message().contains("selected index 2 is out of range"));
}

#[test]
fn text_form_spec_parser_reports_syntax_locations() {
    let error = parse_form_spec(
        r#"
            form "Bad" {
                text name "~N~ame" = "Ada";
            }
            "#,
    )
    .expect_err("missing colon is rejected");

    assert_eq!(error.line(), 3);
    assert_eq!(error.column(), 27);
    assert!(error.message().contains("expected `:`"));
}

#[test]
fn form_spec_implements_from_str_for_text_dsl() {
    let spec = r#"
            form Profile {
                text name: "~N~ame" = "Ada";
                button: "~C~lose";
            }
        "#
    .parse::<FormSpec>()
    .expect("text spec parses via FromStr");

    assert_eq!(spec.title(), "Profile");
    assert_eq!(spec.field_specs()[0].key(), "name");
    assert_eq!(spec.action_specs()[0].action_key(), None);
}

#[test]
fn load_form_spec_reads_and_parses_text_dsl_files() {
    let path = temp_declarative_path("load-form-spec");
    std::fs::write(
        &path,
        r#"
            form Profile {
                text name: "~N~ame" = "Ada";
                default save: "~S~ave";
            }
            "#,
    )
    .expect("test form file is written");

    let spec = load_form_spec(&path).expect("form file loads");
    let _ = std::fs::remove_file(&path);

    assert_eq!(spec.title(), "Profile");
    assert_eq!(spec.field_specs()[0].key(), "name");
    assert_eq!(spec.action_specs()[0].action_key(), Some("save"));
}

#[test]
fn load_spec_helpers_preserve_io_errors_and_wrap_parse_errors() {
    fn assert_invalid_load<T>(
        label: &str,
        load: impl FnOnce(std::path::PathBuf) -> std::io::Result<T>,
    ) {
        let path = temp_declarative_path(label);
        std::fs::write(&path, "this is not declarative UI").expect("invalid file is written");

        let result = load(path.clone());
        let _ = std::fs::remove_file(&path);
        let error = match result {
            Ok(_) => panic!("malformed file reports invalid input"),
            Err(error) => error,
        };

        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert!(error.get_ref().is_some());
    }

    let missing = temp_declarative_path("missing-form-spec");
    assert_eq!(
        load_form_spec(&missing)
            .expect_err("missing form file reports filesystem error")
            .kind(),
        std::io::ErrorKind::NotFound
    );

    assert_invalid_load("invalid-form-spec", load_form_spec);
    assert_invalid_load("invalid-ui-spec", load_ui_spec);
    assert_invalid_load("invalid-component-spec", load_component_spec);
    assert_invalid_load("invalid-ui-document", load_ui_document);
}

#[test]
fn text_ui_spec_parser_builds_ui_specs_with_form_nodes() {
    let spec = parse_ui_spec(
        r#"
            ui {
                form "Profile" {
                    fields {
                        text name: "~N~ame" = "Ada";
                        checkbox logs: "~L~ogs" = true;
                    }
                    actions {
                        default save: "~S~ave";
                    }
                }
                form "Preferences" {
                    fields {
                        select theme: "~T~heme" = ["Light", "Dark"], selected(1);
                    }
                    actions {
                        cancel close: "~C~lose";
                    }
                }
            }
            "#,
    )
    .expect("UI spec parses");

    assert_eq!(spec.len(), 2);
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Form);
    assert_eq!(
        spec.node_specs()[0]
            .form_spec()
            .expect("first node is a form")
            .title(),
        "Profile"
    );
    assert_eq!(
        spec.node_specs()[1]
            .form_spec()
            .expect("second node is a form")
            .field_spec("theme")
            .expect("theme field exists")
            .control()
            .selected_value(),
        Some(1)
    );

    let widgets = spec.clone().build().expect("UI spec builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::Dialog(_)));
    assert!(matches!(widgets[1], WidgetNode::Dialog(_)));

    let mut root = Root::new(Rect::new(0, 0, 80, 28));
    spec.build_into_root(&mut root)
        .expect("UI spec builds into root");
}

#[test]
fn text_ui_spec_parser_builds_window_nodes_with_nested_forms() {
    let spec = parse_ui_spec(
        r#"
            ui {
                window "Workspace" {
                    id: 657;
                    help_ctx: 9;
                    form "Profile" {
                        fields {
                            text name: "~N~ame" = "Ada", required;
                        }
                        actions {
                            default save: "~S~ave";
                        }
                    }
                }
            }
            "#,
    )
    .expect("window UI spec parses");

    assert_eq!(spec.len(), 1);
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Window);
    let window = spec.node_specs()[0]
        .window_spec()
        .expect("root node is a window");
    assert_eq!(window.title(), "Workspace");
    assert_eq!(window.id_hint(), Some(WidgetId::new(657)));
    assert_eq!(window.help_context(), 9);
    assert_eq!(
        window.node_specs()[0]
            .form_spec()
            .expect("child node is a form")
            .title(),
        "Profile"
    );
    assert_eq!(
        spec.state_schema()
            .map(|field| {
                (
                    field.node_index(),
                    field.node_kind(),
                    field.form_title(),
                    field.key(),
                )
            })
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Window, "Profile", "name")]
    );

    let widgets = spec.build().expect("window UI spec builds");
    assert_eq!(widgets.len(), 1);
    assert!(matches!(widgets[0], WidgetNode::Window(_)));
}

#[test]
fn text_ui_spec_parser_builds_layout_nodes() {
    let spec = parse_ui_spec(
        r#"
            ui {
                column {
                    id: 669;
                    gap: 2;
                    padding: 1, 2, 3, 4;
                    align: center;
                    text "Top";
                    row {
                        gap: 1;
                        text "Left";
                        text "Right";
                    }
                }
            }
            "#,
    )
    .expect("layout UI spec parses");

    assert_eq!(spec.len(), 1);
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Layout);
    let layout = spec.schema().layout_schema(0).expect("layout schema");
    assert_eq!(layout.direction(), UiLayoutDirection::Column);
    assert_eq!(layout.id_hint(), Some(WidgetId::new(669)));
    assert_eq!(layout.gap(), 2);
    assert_eq!(layout.padding(), UiPadding::new(1, 2, 3, 4));
    assert_eq!(layout.alignment(), UiLayoutAlignment::Center);
    assert_eq!(layout.node_specs()[1].kind(), UiNodeKind::Layout);
    assert_eq!(
        layout.node_specs()[1]
            .layout_spec()
            .expect("child layout")
            .direction_hint(),
        UiLayoutDirection::Row
    );

    let widgets = spec.build().expect("layout UI spec builds");
    assert_eq!(widgets.len(), 1);
    assert!(matches!(&widgets[0], WidgetNode::Window(window) if window.title() == "Layout"));
}

#[test]
fn text_ui_spec_parser_builds_text_nodes() {
    let spec = parse_ui_spec(
        r#"
            ui {
                text "Welcome";
                window "Workspace" {
                    text "Edit the profile fields below.";
                    form "Profile" {
                        text name: "~N~ame" = "Ada";
                    }
                }
            }
            "#,
    )
    .expect("text UI spec parses");

    assert_eq!(spec.len(), 2);
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Text);
    assert_eq!(
        spec.node_specs()[0]
            .text_spec()
            .expect("root node is text")
            .text(),
        "Welcome"
    );
    let window = spec.node_specs()[1]
        .window_spec()
        .expect("second node is a window");
    assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Text);
    assert_eq!(
        window.node_specs()[0]
            .text_spec()
            .expect("first window child is text")
            .text(),
        "Edit the profile fields below."
    );
    assert_eq!(
        spec.state_schema()
            .map(|field| field.key())
            .collect::<Vec<_>>(),
        vec!["name"]
    );

    let widgets = spec.build().expect("text UI spec builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::StaticText(_)));
    assert!(matches!(widgets[1], WidgetNode::Window(_)));
}

#[test]
fn text_ui_spec_parser_builds_section_nodes() {
    let spec = parse_ui_spec(
        r#"
            ui {
                section "Profile" {
                    id: 662;
                    text "Edit profile data";
                    form "Details" {
                        text name: "~N~ame" = "Ada";
                    }
                }
                window "Workspace" {
                    section "Preferences" {
                        form "Settings" {
                            checkbox logs: "~L~ogs" = true;
                        }
                    }
                }
            }
            "#,
    )
    .expect("section UI spec parses");

    assert_eq!(spec.len(), 2);
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Section);
    let section = spec.node_specs()[0]
        .section_spec()
        .expect("first node is a section");
    assert_eq!(section.title(), "Profile");
    assert_eq!(section.id_hint(), Some(WidgetId::new(662)));
    assert_eq!(section.node_specs()[0].kind(), UiNodeKind::Text);

    let window = spec.node_specs()[1]
        .window_spec()
        .expect("second node is a window");
    assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Section);
    assert_eq!(
        spec.state_schema()
            .map(|field| (field.node_kind(), field.form_title(), field.key()))
            .collect::<Vec<_>>(),
        vec![
            (UiNodeKind::Section, "Details", "name"),
            (UiNodeKind::Window, "Settings", "logs"),
        ]
    );

    let widgets = spec.build().expect("section UI spec builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::Window(_)));
    assert!(matches!(widgets[1], WidgetNode::Window(_)));
}

#[test]
fn text_ui_spec_parser_builds_tabs_nodes() {
    let spec = parse_ui_spec(
        r#"
            ui {
                tabs {
                    id: 665;
                    help_ctx: 11;
                    render_mode: compact;
                    page "~G~eneral" {
                        shortcut: "g";
                        text "Edit profile data";
                        form "Profile" {
                            text name: "~N~ame" = "Ada";
                        }
                    }
                    page "~A~dvanced" {
                        disabled: true;
                        text "Not available";
                    }
                }
                window "Workspace" {
                    tabs {
                        page "~O~ptions" {
                            form "Options" {
                                checkbox logs: "~L~ogs" = true;
                            }
                        }
                    }
                }
            }
            "#,
    )
    .expect("tabs UI spec parses");

    assert_eq!(spec.len(), 2);
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Tabs);
    let tabs = spec.node_specs()[0]
        .tabs_spec()
        .expect("first node is tabs");
    assert_eq!(tabs.id_hint(), Some(WidgetId::new(665)));
    assert_eq!(tabs.help_context(), 11);
    assert_eq!(tabs.render_mode_hint(), TabRenderMode::Compact);
    assert_eq!(tabs.page_specs()[0].title(), "~G~eneral");
    assert_eq!(tabs.page_specs()[0].shortcut_hint(), Some('g'));
    assert!(tabs.page_specs()[1].disabled_hint());

    let window = spec.node_specs()[1]
        .window_spec()
        .expect("second node is a window");
    assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Tabs);
    assert_eq!(
        spec.state_schema()
            .map(|field| (field.node_kind(), field.form_title(), field.key()))
            .collect::<Vec<_>>(),
        vec![
            (UiNodeKind::Tabs, "Profile", "name"),
            (UiNodeKind::Window, "Options", "logs"),
        ]
    );

    let widgets = spec.build().expect("tabs UI spec builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::Tab(_)));
    assert!(matches!(widgets[1], WidgetNode::Window(_)));
}

#[test]
fn text_ui_spec_parser_builds_component_instance_nodes() {
    let spec = parse_ui_spec(
        r#"
            ui {
                component ProfileView {
                    name: "Ada";
                    logs: true;
                    theme: 2;
                }
                window "Workspace" {
                    component ProfileView {
                        name: "Grace";
                    }
                }
            }
            "#,
    )
    .expect("component instance UI spec parses");

    assert_eq!(spec.len(), 2);
    assert_eq!(spec.node_specs()[0].kind(), UiNodeKind::Component);
    let root_component = spec
        .schema()
        .component_schema(0)
        .expect("root component node exists");
    assert_eq!(root_component.name(), "ProfileView");
    assert_eq!(
        root_component
            .property_schema()
            .map(|property| (
                property.name(),
                property.value_kind(),
                property.value_text()
            ))
            .collect::<Vec<_>>(),
        vec![
            ("name", UiPropertyValueKind::String, "Ada"),
            ("logs", UiPropertyValueKind::Bool, "true"),
            ("theme", UiPropertyValueKind::Integer, "2"),
        ]
    );
    let window = spec.node_specs()[1]
        .window_spec()
        .expect("second node is a window");
    assert_eq!(window.node_specs()[0].kind(), UiNodeKind::Component);
    assert_eq!(
        window.node_specs()[0]
            .component_spec()
            .expect("window child is a component")
            .property_assignment("name")
            .expect("name assignment exists")
            .value()
            .value(),
        "Grace"
    );
    assert_eq!(
        spec.build().unwrap_err(),
        UiSpecError::UnresolvedComponent {
            index: 0,
            name: "ProfileView".to_string()
        }
    );
}

#[test]
fn text_ui_spec_parser_builds_scoped_component_instance_nodes() {
    let spec = parse_ui_spec(
        r#"
            ui {
                component profile: ProfileView {
                    name: "Ada";
                }
                component ProfileView {
                    name: "Grace";
                }
            }
            "#,
    )
    .expect("scoped component instance UI spec parses");

    let scoped = spec
        .schema()
        .component_schema(0)
        .expect("scoped component node exists");
    let unscoped = spec
        .schema()
        .component_schema(1)
        .expect("unscoped component node exists");

    assert_eq!(scoped.name(), "ProfileView");
    assert_eq!(scoped.binding_scope(), Some("profile"));
    assert_eq!(scoped.property("name").unwrap().value_text(), "Ada");
    assert_eq!(unscoped.name(), "ProfileView");
    assert_eq!(unscoped.binding_scope(), None);
    assert_eq!(unscoped.property("name").unwrap().value_text(), "Grace");
}

#[test]
fn text_component_parser_builds_named_components() {
    let component = parse_component_spec(
        r#"
            component ProfileView {
                property string name = "Ada";
                property bool logs = true;
                property usize theme = 2;
                text "Edit profile data";
                window "Workspace" {
                    form "Profile" {
                        text name: "~N~ame" = "Ada";
                        default save: "~S~ave";
                    }
                }
            }
            "#,
    )
    .expect("component spec parses");

    assert_eq!(component.name(), "ProfileView");
    assert_eq!(
        component
            .schema()
            .property_schema()
            .map(|property| (
                property.name(),
                property.state_type(),
                property.default_value()
            ))
            .collect::<Vec<_>>(),
        vec![
            ("name", FormStateType::String, Some("Ada")),
            ("logs", FormStateType::Bool, Some("true")),
            ("theme", FormStateType::Usize, Some("2")),
        ]
    );
    assert_eq!(component.initial_state().get("name"), Some("Ada"));
    assert_eq!(component.len(), 2);
    assert_eq!(
        component
            .node_schema()
            .map(|node| (node.index(), node.kind()))
            .collect::<Vec<_>>(),
        vec![(0, UiNodeKind::Text), (1, UiNodeKind::Window)]
    );
    assert_eq!(
        component
            .state_schema()
            .map(|field| (field.node_kind(), field.form_title(), field.key()))
            .collect::<Vec<_>>(),
        vec![(UiNodeKind::Window, "Profile", "name")]
    );
    assert_eq!(
        component
            .action_schema()
            .map(|action| (action.node_kind(), action.form_title(), action.key()))
            .collect::<Vec<_>>(),
        vec![(UiNodeKind::Window, "Profile", "save")]
    );

    let widgets = component.build().expect("component builds");
    assert_eq!(widgets.len(), 2);
    assert!(matches!(widgets[0], WidgetNode::StaticText(_)));
    assert!(matches!(widgets[1], WidgetNode::Window(_)));
}

#[test]
fn text_component_parser_rejects_duplicate_properties() {
    let error = parse_component_spec(
        r#"
            component Bad {
                property string name;
                property bool name = true;
            }
            "#,
    )
    .expect_err("duplicate component property is rejected");

    assert!(error.message().contains("duplicate component property"));
    assert!(error.message().contains("name"));
}

#[test]
fn component_spec_implements_from_str_and_loads_from_text_files() {
    let component = r#"
            component ProfileView {
                property string name = "Ada";
                form Profile {
                    text name: "~N~ame" = "Ada";
                }
            }
        "#
    .parse::<UiComponentSpec>()
    .expect("component parses via FromStr");
    assert_eq!(component.name(), "ProfileView");
    assert_eq!(
        component.property_spec("name").unwrap().default_value(),
        Some("Ada")
    );
    assert_eq!(component.len(), 1);

    let mut path = std::env::temp_dir();
    path.push(format!(
        "fvision-load-component-spec-{}-{}.fvui",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock is after unix epoch")
            .as_nanos()
    ));
    std::fs::write(
        &path,
        r#"
            component ProfileView {
                property string name = "Ada";
                form Profile {
                    text name: "~N~ame" = "Ada";
                }
            }
            "#,
    )
    .expect("test component file is written");

    let loaded = load_component_spec(&path).expect("component file loads");
    let _ = std::fs::remove_file(&path);

    assert_eq!(loaded.name(), "ProfileView");
    assert_eq!(
        loaded
            .schema()
            .property("name")
            .expect("name property exists")
            .default_value(),
        Some("Ada")
    );
    assert_eq!(
        loaded.node_specs()[0]
            .form_spec()
            .expect("component child is a form")
            .title(),
        "Profile"
    );
}

#[test]
fn text_ui_spec_parser_uses_indexed_ui_validation() {
    let error = parse_ui_spec(
        r#"
            ui {
                form "Ok" {
                    text name: "~N~ame";
                }
                form "Bad" {
                    text name: "~N~ame";
                    text name: "~O~ther";
                }
            }
            "#,
    )
    .expect_err("duplicate field in nested form is rejected");

    assert!(error.message().contains("invalid UI specification"));
    assert!(error.message().contains("invalid form node at index 1"));
    assert!(error.message().contains("duplicate field key"));
}

#[test]
fn text_ui_spec_parser_uses_nested_window_validation() {
    let error = parse_ui_spec(
        r#"
            ui {
                window "Workspace" {
                    form "Ok" {
                        text name: "~N~ame";
                    }
                    form "Bad" {
                        text name: "~N~ame";
                        text name: "~O~ther";
                    }
                }
            }
            "#,
    )
    .expect_err("duplicate field in nested window form is rejected");

    assert!(error.message().contains("invalid UI specification"));
    assert!(error.message().contains("invalid window node at index 0"));
    assert!(error.message().contains("invalid form node at index 1"));
    assert!(error.message().contains("duplicate field key"));
}

#[test]
fn text_ui_spec_parser_rejects_unknown_ui_nodes() {
    let error = parse_ui_spec(
        r#"
            ui {
                label "Nope";
            }
            "#,
    )
    .expect_err("unknown UI node is rejected");

    assert_eq!(error.line(), 3);
    assert!(error.message().contains("unknown UI node `label`"));

    let error = parse_ui_spec(
        r#"
            ui {
                window "Workspace" {
                    label: "Nope";
                }
            }
            "#,
    )
    .expect_err("unknown window statement is rejected");

    assert_eq!(error.line(), 4);
    assert!(error.message().contains("unknown window statement `label`"));
}

#[test]
fn ui_spec_implements_from_str_and_loads_from_text_files() {
    let spec = r#"
            ui {
                form Profile {
                    text name: "~N~ame" = "Ada";
                }
            }
        "#
    .parse::<UiSpec>()
    .expect("UI spec parses via FromStr");
    assert_eq!(spec.len(), 1);

    let mut path = std::env::temp_dir();
    path.push(format!(
        "fvision-load-ui-spec-{}-{}.fvui",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock is after unix epoch")
            .as_nanos()
    ));
    std::fs::write(
        &path,
        r#"
            ui {
                form Profile {
                    text name: "~N~ame" = "Ada";
                }
            }
            "#,
    )
    .expect("test UI file is written");

    let loaded = load_ui_spec(&path).expect("UI file loads");
    let _ = std::fs::remove_file(&path);

    assert_eq!(loaded.len(), 1);
    assert_eq!(
        loaded.node_specs()[0]
            .form_spec()
            .expect("loaded node is a form")
            .title(),
        "Profile"
    );
}

#[test]
fn keyed_field_widget_ids_are_stable_when_reordered() {
    let first = dialog("User")
        .id(WidgetId::new(650))
        .form()
        .keyed_field("name", "~N~ame", input())
        .keyed_field("city", "~C~ity", input())
        .build();
    let second = dialog("User")
        .id(WidgetId::new(650))
        .form()
        .keyed_field("city", "~C~ity", input())
        .keyed_field("name", "~N~ame", input())
        .build();

    let first_name = first.field("name").expect("first name");
    let second_name = second.field("name").expect("second name");
    assert_eq!(first_name.input_id(), second_name.input_id());
    assert_eq!(first_name.label_id(), second_name.label_id());
    assert_ne!(first.field_input_id("name"), first.field_input_id("city"));
}

#[test]
fn linked_field_mnemonic_focuses_input() {
    let form = dialog("User")
        .id(WidgetId::new(700))
        .form()
        .keyed_field("name", "~N~ame", input().text("Ada"))
        .build();
    let input_id = form.field_input_id("name").expect("field id");
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form);

    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('n'),
        modifiers: Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    }));
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('!'),
        modifiers: Modifiers::default(),
    }));

    assert_eq!(root.input_line_text_value(input_id).as_deref(), Some("!"));
}

#[test]
fn default_buttons_emit_modal_commands() {
    let form = dialog("User")
        .id(WidgetId::new(800))
        .form()
        .field("~N~ame", input().text("Ada"))
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    assert!(root.begin_modal(form.into()));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, Some(CM_OK));
}

#[test]
fn required_fields_block_default_completion() {
    let form = dialog("User")
        .id(WidgetId::new(900))
        .form()
        .keyed_field("name", "~N~ame", input().required())
        .build();
    let input_id = form.field_input_id("name").expect("field id");
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    assert!(root.begin_modal(form.into()));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, None);
    assert_eq!(root.input_line_text_value(input_id).as_deref(), Some(""));
}

#[test]
fn action_buttons_expose_semantic_handles() {
    let form = dialog("Actions")
        .id(WidgetId::new(850))
        .form()
        .button(button("~P~review").action("preview"))
        .button(button("~C~ancel").cancel().action("cancel"))
        .build();
    let reordered = dialog("Actions")
        .id(WidgetId::new(850))
        .form()
        .button(button("~C~ancel").cancel().action("cancel"))
        .button(button("~P~review").action("preview"))
        .build();

    let preview = form.action("preview").expect("preview action");
    assert_eq!(preview.key(), "preview");
    assert_eq!(preview.label(), "~P~review");
    assert_ne!(preview.command(), CM_OK);
    assert_ne!(preview.command(), CM_CANCEL);
    assert_eq!(preview.role(), ButtonRole::Normal);
    assert_eq!(
        form.action_for_command(preview.command())
            .map(FormAction::key),
        Some("preview")
    );
    let reordered_preview = reordered.action("preview").expect("reordered preview");
    assert_eq!(preview.button_id(), reordered_preview.button_id());
    assert_eq!(preview.command(), reordered_preview.command());

    let cancel = form.action("cancel").expect("cancel action");
    assert_eq!(cancel.command(), CM_CANCEL);
    assert_eq!(cancel.role(), ButtonRole::Cancel);
}

#[test]
fn tracked_ui_build_returns_semantic_runtime_bindings() {
    let spec = ui().form(
        form_spec("User")
            .id(WidgetId::new(8_100))
            .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
            .action(FormActionSpec::action("save", "~S~ave").default())
            .action(FormActionSpec::action("cancel", "~C~ancel").cancel()),
    );

    let result = spec.build_tracked().expect("tracked UI builds");
    let mounted = result.mounted_ui();
    let name = mounted.field("name").expect("name field is tracked");
    let save = mounted.action("save").expect("save action is tracked");
    let cancel = mounted.action("cancel").expect("cancel action is tracked");

    assert_eq!(name.label(), "~N~ame");
    assert_eq!(name.state_type(), FormStateType::String);
    assert_ne!(save.command(), CM_OK);
    assert_ne!(cancel.command(), CM_CANCEL);
    assert_eq!(save.role(), ButtonRole::Default);
    assert_eq!(cancel.role(), ButtonRole::Cancel);
    assert_eq!(
        mounted
            .action_for_command(save.command())
            .map(MountedUiAction::key),
        Some("save")
    );
}

#[test]
fn modal_form_command_policy_remains_classic() {
    let form = form_spec("User")
        .id(WidgetId::new(8_120))
        .action(FormActionSpec::action("save", "~S~ave").default())
        .action(FormActionSpec::action("cancel", "~C~ancel").cancel())
        .build()
        .expect("modal form builds");

    assert_eq!(form.action("save").map(FormAction::command), Some(CM_OK));
    assert_eq!(
        form.action("cancel").map(FormAction::command),
        Some(CM_CANCEL)
    );
}

#[test]
fn tracked_ui_rejects_conflicting_action_commands() {
    let spec = ui()
        .form(
            form_spec("One")
                .id(WidgetId::new(8_130))
                .action(FormActionSpec::action("first", "~F~irst").command(CM_HELP)),
        )
        .form(
            form_spec("Two")
                .id(WidgetId::new(8_140))
                .action(FormActionSpec::action("second", "~S~econd").command(CM_HELP)),
        );

    let error = spec
        .build_tracked()
        .expect_err("conflicting semantic commands are rejected");

    assert!(matches!(
        error,
        UiSpecError::InvalidRuntimeBindings {
            source: MountedUiError::ConflictingActionCommand { .. }
        }
    ));
}

#[test]
fn mounted_ui_reads_current_state_best_effort() {
    let result = ui()
        .form(
            form_spec("User")
                .id(WidgetId::new(8_150))
                .field(FormFieldSpec::text("name", "~N~ame", "")),
        )
        .build_tracked()
        .expect("tracked UI builds");
    let (widgets, mounted) = result.into_parts();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    for widget in widgets {
        root.push_child(widget);
    }
    let name_id = mounted.field("name").expect("name field").widget_id();
    root.set_focus(name_id);
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('G'),
        modifiers: Modifiers::default(),
    }));

    let state = mounted.read_state(&root);

    assert_eq!(state.get("name"), Some("G"));
}

#[test]
fn mounted_ui_action_result_captures_metadata_and_state() {
    let result = ui()
        .form(
            form_spec("User")
                .id(WidgetId::new(8_170))
                .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                .action(FormActionSpec::action("save", "~S~ave").default()),
        )
        .build_tracked()
        .expect("tracked UI builds");
    let (widgets, mounted) = result.into_parts();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    for widget in widgets {
        root.push_child(widget);
    }
    let save = mounted.action("save").expect("save action").clone();

    let action_result = mounted
        .action_result_for_command(save.command(), &root)
        .expect("save action result");

    assert_eq!(action_result.action(), &save);
    assert_eq!(action_result.key(), "save");
    assert_eq!(action_result.action_key(), "save");
    assert_eq!(action_result.label(), "~S~ave");
    assert_eq!(action_result.command(), save.command());
    assert_eq!(action_result.role(), ButtonRole::Default);
    assert_eq!(action_result.context(), Some("node[0].form(User)"));
    assert!(action_result.is("save"));
    assert_eq!(action_result.value("name"), Some("Ada"));
    assert_eq!(action_result.state().get("name"), Some("Ada"));
    assert_eq!(action_result.into_state().get("name"), Some("Ada"));
}

#[test]
fn mounted_ui_action_result_unknown_command_skips_readback() {
    let result = ui()
        .form(
            form_spec("User")
                .id(WidgetId::new(8_180))
                .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                .action(FormActionSpec::action("save", "~S~ave")),
        )
        .build_tracked()
        .expect("tracked UI builds");
    let mounted = result.into_mounted_ui();
    let empty_root = Root::new(Rect::new(0, 0, 60, 18));
    let unknown = CommandId::new(0x7fff_fefe);

    assert_eq!(
        mounted.action_result_for_command(unknown, &empty_root),
        None
    );
    assert_eq!(
        mounted.action_result_for_command_checked(unknown, &empty_root),
        Ok(None)
    );
}

#[test]
fn mounted_ui_action_result_handles_missing_fields_by_readback_mode() {
    let result = ui()
        .form(
            form_spec("User")
                .id(WidgetId::new(8_190))
                .field(FormFieldSpec::text("name", "~N~ame", "Ada"))
                .action(FormActionSpec::action("save", "~S~ave")),
        )
        .build_tracked()
        .expect("tracked UI builds");
    let mounted = result.into_mounted_ui();
    let save_command = mounted.action("save").expect("save action").command();
    let empty_root = Root::new(Rect::new(0, 0, 60, 18));

    let best_effort = mounted
        .action_result_for_command(save_command, &empty_root)
        .expect("known command still returns an action result");

    assert_eq!(best_effort.key(), "save");
    assert_eq!(best_effort.state().get("name"), None);
    assert!(matches!(
        mounted.action_result_for_command_checked(save_command, &empty_root),
        Err(MountedUiError::MissingField { .. })
    ));
}

#[test]
fn mounted_ui_action_result_applies_captured_state_to_form_state() {
    let result = ui()
        .form(
            form_spec("User")
                .id(WidgetId::new(8_200))
                .field(FormFieldSpec::text("name", "~N~ame", "Grace"))
                .action(FormActionSpec::action("save", "~S~ave").default()),
        )
        .build_tracked()
        .expect("tracked UI builds");
    let (widgets, mounted) = result.into_parts();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    for widget in widgets {
        root.push_child(widget);
    }
    let save_command = mounted.action("save").expect("save action").command();
    let action_result = mounted
        .action_result_for_command(save_command, &root)
        .expect("save result");
    let mut state = FormState::from_pairs([("name", "Ada"), ("city", "Zurich")]);

    assert!(action_result.apply_to_state(&mut state));
    assert_eq!(state.get("name"), Some("Grace"));
    assert_eq!(state.get("city"), Some("Zurich"));

    let missing = mounted
        .action_result_for_command(save_command, &Root::new(Rect::new(0, 0, 60, 18)))
        .expect("best-effort action result without fields");
    assert!(!missing.apply_to_state(&mut state));
}

#[test]
fn mounted_ui_action_result_state_updates_form_data_explicitly() {
    #[derive(Debug, Default, PartialEq, Eq)]
    struct Profile {
        name: String,
    }

    impl FormData for Profile {
        type Error = FormDataError;

        fn to_form_state(&self) -> FormState {
            FormState::from_pairs([("name", self.name.as_str())])
        }

        fn update_from_form_state(&mut self, state: &FormState) -> Result<(), Self::Error> {
            self.name = state.require_string("name")?;
            Ok(())
        }
    }

    let result = ui()
        .form(
            form_spec("User")
                .id(WidgetId::new(8_210))
                .field(FormFieldSpec::text("name", "~N~ame", "Grace"))
                .action(FormActionSpec::action("save", "~S~ave").default())
                .action(FormActionSpec::action("cancel", "~C~ancel").cancel()),
        )
        .build_tracked()
        .expect("tracked UI builds");
    let (widgets, mounted) = result.into_parts();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    for widget in widgets {
        root.push_child(widget);
    }
    let mut profile = Profile::default();
    let save_command = mounted.action("save").expect("save action").command();
    let action_result = mounted
        .action_result_for_command(save_command, &root)
        .expect("save result");

    if action_result.is("save") {
        action_result
            .update_data(&mut profile)
            .expect("profile accepts mounted state");
    }

    assert_eq!(
        profile,
        Profile {
            name: "Grace".to_string()
        }
    );
}

#[test]
fn mounted_ui_action_result_update_data_returns_adapter_errors() {
    #[derive(Debug, Default, PartialEq, Eq)]
    struct Profile {
        name: String,
    }

    impl FormData for Profile {
        type Error = FormDataError;

        fn to_form_state(&self) -> FormState {
            FormState::from_pairs([("name", self.name.as_str())])
        }

        fn update_from_form_state(&mut self, state: &FormState) -> Result<(), Self::Error> {
            self.name = state.require_string("name")?;
            Ok(())
        }
    }

    let result = ui()
        .form(
            form_spec("User")
                .id(WidgetId::new(8_220))
                .action(FormActionSpec::action("save", "~S~ave").default()),
        )
        .build_tracked()
        .expect("tracked UI builds");
    let (widgets, mounted) = result.into_parts();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    for widget in widgets {
        root.push_child(widget);
    }
    let save_command = mounted.action("save").expect("save action").command();
    let action_result = mounted
        .action_result_for_command(save_command, &root)
        .expect("save result");
    let mut profile = Profile::default();

    let error = action_result
        .update_data(&mut profile)
        .expect_err("missing captured name is reported");

    assert_eq!(error.message(), "missing form value `name`");
    assert_eq!(profile, Profile::default());
}

#[test]
fn mounted_ui_checked_readback_reports_missing_and_invalid_fields() {
    let result = ui()
        .form(
            form_spec("User")
                .id(WidgetId::new(8_160))
                .field(FormFieldSpec::integer("age", "~A~ge", 0)),
        )
        .build_tracked()
        .expect("tracked UI builds");
    let (widgets, mounted) = result.into_parts();
    let empty_root = Root::new(Rect::new(0, 0, 60, 18));

    assert!(matches!(
        mounted.read_state_checked(&empty_root),
        Err(MountedUiError::MissingField { .. })
    ));

    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    for widget in widgets {
        root.push_child(widget);
    }
    let age_id = mounted.field("age").expect("age field").widget_id();
    root.set_focus(age_id);
    let _ = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Char('x'),
        modifiers: Modifiers::default(),
    }));

    assert!(matches!(
        mounted.read_state_checked(&root),
        Err(MountedUiError::InvalidField { .. })
    ));
}

#[test]
fn button_commands_can_be_overridden() {
    let custom = CommandId::new(4242);
    let form = dialog("Action")
        .form()
        .button(button("~R~un").default().command(custom))
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 12));
    assert!(root.begin_modal(form.into()));

    let command = root.handle_event(&Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: Modifiers::default(),
    }));

    assert_eq!(command, Some(custom));
}

#[test]
fn bound_fields_read_initial_text_from_state() {
    let state = FormState::from_pairs([("name", "Ada"), ("city", "Berlin")]);
    let form = dialog("User")
        .id(WidgetId::new(950))
        .form()
        .bound_field("name", "~N~ame", input(), &state)
        .bound_field("city", "~C~ity", input(), &state)
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form);

    let text = rendered_text(&root);
    assert!(text.contains("Ada"));
    assert!(text.contains("Berlin"));
}

#[test]
fn form_values_apply_to_state_by_key() {
    let form = dialog("User")
        .id(WidgetId::new(960))
        .form()
        .keyed_field("name", "~N~ame", input().text("Ada"))
        .keyed_field("city", "~C~ity", input().text("Berlin"))
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);
    let mut state = FormState::from_pairs([("name", "Old"), ("other", "Keep")]);

    assert!(values.apply_to_state(&mut state));
    assert_eq!(state.get("name"), Some("Ada"));
    assert_eq!(state.get("city"), Some("Berlin"));
    assert_eq!(state.get("other"), Some("Keep"));
}

#[test]
fn integer_inputs_render_and_parse_values() {
    let form = dialog("User")
        .id(WidgetId::new(970))
        .form()
        .keyed_field("age", "~A~ge", int_input(42).range(0, 120))
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());

    let text = rendered_text(&root);
    let values = form.values_from_root(&root);
    assert!(text.contains("42"));
    assert_eq!(values.get_i64("age").expect("age parses"), Some(42));
}

#[test]
fn integer_values_report_parse_errors() {
    let form = dialog("User")
        .id(WidgetId::new(980))
        .form()
        .keyed_field("age", "~A~ge", input().text("oops"))
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert!(values.get_i64("age").is_err());
    assert_eq!(values.get_i64("missing").expect("missing is ok"), None);
}

#[test]
fn form_state_supports_integer_values() {
    let mut state = FormState::new();
    state.set_i64("age", 37);
    let form = dialog("User")
        .id(WidgetId::new(990))
        .form()
        .bound_field("age", "~A~ge", input().range(0, 120), &state)
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(state.get_i64("age").expect("state parses"), Some(37));
    assert_eq!(values.get_i64("age").expect("value parses"), Some(37));
}

#[test]
fn checkbox_fields_render_and_collect_boolean_values() {
    let form = dialog("Settings")
        .id(WidgetId::new(1_000))
        .form()
        .checkbox_field("logs", "~L~ogs", checkbox(true))
        .checkbox_field("debug", "~D~ebug", checkbox(false))
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());

    let text = rendered_text(&root);
    let values = form.values_from_root(&root);
    assert!(text.contains("[X] Logs"));
    assert!(text.contains("[ ] Debug"));
    assert_eq!(values.get_bool("logs"), Some(true));
    assert_eq!(values.get_bool("debug"), Some(false));
    assert_eq!(
        values
            .fields()
            .iter()
            .find(|field| field.key() == Some("logs"))
            .map(FormFieldValue::kind),
        Some(FormFieldKind::Bool)
    );
}

#[test]
fn bound_checkbox_fields_read_initial_state_and_apply_back() {
    let mut state = FormState::new();
    state.set_bool("logs", true);
    let form = dialog("Settings")
        .id(WidgetId::new(1_010))
        .form()
        .bound_checkbox_field("logs", "~L~ogs", checkbox(false), &state)
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get_bool("logs"), Some(true));
    state.set_bool("logs", false);
    assert!(values.apply_to_state(&mut state));
    assert_eq!(state.get_bool("logs"), Some(true));
}

#[test]
fn choice_fields_render_and_collect_selected_index() {
    let form = dialog("Settings")
        .id(WidgetId::new(1_020))
        .form()
        .choice_field(
            "theme",
            "~T~heme",
            choice(["~L~ight", "~D~ark", "~S~ystem"]).selected(1),
        )
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());

    let text = rendered_text(&root);
    let values = form.values_from_root(&root);
    assert!(text.contains("(*) Dark"));
    assert!(text.contains("( ) Light"));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    assert_eq!(
        values
            .fields()
            .iter()
            .find(|field| field.key() == Some("theme"))
            .map(FormFieldValue::kind),
        Some(FormFieldKind::Choice)
    );
}

#[test]
fn bound_choice_fields_read_initial_state_and_apply_back() {
    let mut state = FormState::new();
    state.set_usize("theme", 2);
    let form = dialog("Settings")
        .id(WidgetId::new(1_030))
        .form()
        .bound_choice_field(
            "theme",
            "~T~heme",
            choice(["~L~ight", "~D~ark", "~S~ystem"]),
            &state,
        )
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(2));
    state.set_usize("theme", 0);
    assert!(values.apply_to_state(&mut state));
    assert_eq!(state.get_usize("theme").expect("state parses"), Some(2));
}

#[test]
fn select_fields_render_and_collect_selected_index() {
    let form = dialog("Settings")
        .id(WidgetId::new(1_040))
        .form()
        .select_field(
            "theme",
            "~T~heme",
            select(["Light", "Dark", "System"]).selected(1),
        )
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());

    let text = rendered_text(&root);
    let values = form.values_from_root(&root);
    assert!(text.contains("Dark"));
    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(1));
    assert_eq!(
        values
            .fields()
            .iter()
            .find(|field| field.key() == Some("theme"))
            .map(FormFieldValue::kind),
        Some(FormFieldKind::Select)
    );
}

#[test]
fn bound_select_fields_read_initial_state_and_apply_back() {
    let mut state = FormState::new();
    state.set_usize("theme", 2);
    let form = dialog("Settings")
        .id(WidgetId::new(1_050))
        .form()
        .bound_select_field(
            "theme",
            "~T~heme",
            select(["Light", "Dark", "System"]),
            &state,
        )
        .build();
    let mut root = Root::new(Rect::new(0, 0, 60, 18));
    root.push_child(form.clone());
    let values = form.values_from_root(&root);

    assert_eq!(values.get_usize("theme").expect("theme parses"), Some(2));
    state.set_usize("theme", 0);
    assert!(values.apply_to_state(&mut state));
    assert_eq!(state.get_usize("theme").expect("state parses"), Some(2));
}

#[test]
fn form_result_can_apply_only_when_accepted() {
    let values = FormValues::collect(
        &[FormField {
            key: Some("name".to_string()),
            label: "~N~ame".to_string(),
            label_id: WidgetId::new(1),
            input_id: WidgetId::new(2),
            kind: FormFieldKind::Text,
        }],
        |_| Some("Ada".to_string()),
    );
    let cancel = FormDialogResult::new(Some(CM_CANCEL), values.clone());
    let ok = FormDialogResult::new(Some(CM_OK), values);
    let mut state = FormState::from_pairs([("name", "Old")]);

    assert!(!cancel.apply_accepted_to_state(&mut state));
    assert_eq!(state.get("name"), Some("Old"));
    assert!(ok.apply_accepted_to_state(&mut state));
    assert_eq!(state.get("name"), Some("Ada"));
}

#[test]
fn form_result_exposes_semantic_action_metadata() {
    let form = dialog("Actions")
        .form()
        .button(button("~P~review").action("preview"))
        .button(button("~C~ancel").cancel().action("cancel"))
        .build();
    let preview = form.action("preview").expect("preview action");
    let action_result = FormActionResult::from_action(preview);
    let result = FormDialogResult::new_with_action_result(
        Some(preview.command()),
        Some(action_result.clone()),
        FormValues::default(),
    );

    assert_eq!(action_result.key(), "preview");
    assert_eq!(action_result.label_value(), Some("~P~review"));
    assert_eq!(action_result.command_value(), Some(preview.command()));
    assert_eq!(action_result.role_value(), Some(ButtonRole::Normal));
    assert_eq!(result.action_key(), Some("preview"));
    assert_eq!(result.action(), Some(&action_result));
    assert!(result.is_action("preview"));

    let spec = form_spec("Actions").actions([
        FormActionSpec::action("preview", "~P~review").command(CM_HELP),
        FormActionSpec::action("cancel", "~C~ancel").cancel(),
    ]);
    let key_only = FormDialogResult::new_with_action(
        Some(CM_HELP),
        Some("preview".to_string()),
        FormValues::default(),
    );
    let binding = key_only
        .action_binding(spec.schema())
        .expect("schema resolves action result");
    assert_eq!(binding.key(), "preview");
    assert_eq!(binding.label(), "~P~review");
    assert_eq!(binding.role(), ButtonRole::Normal);
    assert_eq!(binding.command_hint(), Some(CM_HELP));
}

#[test]
fn form_values_required_accessors_report_typed_errors() {
    let mut values = FormValues::default();
    values.keyed.insert("name".to_string(), "Ada".to_string());
    values.keyed.insert("age".to_string(), "37".to_string());
    values.keyed.insert("logs".to_string(), "true".to_string());
    values.keyed.insert("theme".to_string(), "2".to_string());
    values
        .keyed
        .insert("bad_number".to_string(), "oops".to_string());
    values
        .keyed
        .insert("bad_bool".to_string(), "yes".to_string());

    assert_eq!(values.require("name").expect("name exists"), "Ada");
    assert_eq!(values.require_string("name").expect("name exists"), "Ada");
    assert_eq!(values.require_i64("age").expect("age parses"), 37);
    assert_eq!(values.require_usize("theme").expect("theme parses"), 2);
    assert!(values.require_bool("logs").expect("logs parses"));
    assert_eq!(
        values.require("missing").expect_err("missing is reported"),
        FormDataError::missing_key("missing")
    );
    assert_eq!(
        values
            .require_i64("bad_number")
            .expect_err("bad integer is reported")
            .message(),
        "invalid form value for `bad_number`: invalid digit found in string"
    );
    assert_eq!(
        values
            .require_bool("bad_bool")
            .expect_err("bad bool is reported")
            .message(),
        "invalid form value for `bad_bool`: expected true or false"
    );

    let result = FormDialogResult::new(Some(CM_OK), values);
    assert_eq!(result.require_value("name").expect("name exists"), "Ada");
    assert_eq!(
        result.require_value_string("name").expect("name exists"),
        "Ada"
    );
    assert_eq!(result.require_value_i64("age").expect("age parses"), 37);
    assert_eq!(
        result.require_value_usize("theme").expect("theme parses"),
        2
    );
    assert!(result.require_value_bool("logs").expect("logs parses"));
    assert_eq!(
        result
            .require_value("missing")
            .expect_err("missing is reported"),
        FormDataError::missing_key("missing")
    );
    assert_eq!(
        result
            .require_value_i64("bad_number")
            .expect_err("bad integer is reported")
            .message(),
        "invalid form value for `bad_number`: invalid digit found in string"
    );
    assert_eq!(
        result
            .require_value_bool("bad_bool")
            .expect_err("bad bool is reported")
            .message(),
        "invalid form value for `bad_bool`: expected true or false"
    );
}

#[test]
fn form_state_implements_form_data_adapter() {
    let mut data = FormState::from_pairs([("name", "Old")]);
    let mut state = data.to_form_state();

    state.set("name", "Ada");
    state.set_bool("logs", true);
    data.update_from_form_state(&state)
        .expect("form state update is infallible");

    assert_eq!(data.get("name"), Some("Ada"));
    assert_eq!(data.get_bool("logs"), Some(true));
}

#[test]
fn form_data_error_reports_missing_and_invalid_values() {
    let missing = FormDataError::missing_key("name");
    let invalid = FormDataError::invalid_value("age", "not a number");

    assert_eq!(missing.message(), "missing form value `name`");
    assert_eq!(
        invalid.to_string(),
        "invalid form value for `age`: not a number"
    );
}

#[test]
fn form_state_required_accessors_report_typed_adapter_errors() {
    let state = FormState::from_pairs([
        ("name", "Ada"),
        ("age", "37"),
        ("logs", "true"),
        ("theme", "2"),
        ("bad_number", "oops"),
        ("bad_bool", "yes"),
    ]);

    assert_eq!(state.require("name").expect("name exists"), "Ada");
    assert_eq!(state.require_string("name").expect("name exists"), "Ada");
    assert_eq!(state.require_i64("age").expect("age parses"), 37);
    assert_eq!(state.require_usize("theme").expect("theme parses"), 2);
    assert!(state.require_bool("logs").expect("logs parses"));

    assert_eq!(
        state.require("missing").expect_err("missing is reported"),
        FormDataError::missing_key("missing")
    );
    assert_eq!(
        state
            .require_i64("bad_number")
            .expect_err("bad integer is reported")
            .message(),
        "invalid form value for `bad_number`: invalid digit found in string"
    );
    assert_eq!(
        state
            .require_bool("bad_bool")
            .expect_err("bad bool is reported")
            .message(),
        "invalid form value for `bad_bool`: expected true or false"
    );
}

#[test]
fn responsive_size_policies_replace_exact_dialog_bounds() {
    let mut form = dialog("Exact")
        .form()
        .width_policy(AxisSizePolicy::new(AxisSizeTarget::Cells(42)))
        .height_policy(AxisSizePolicy::new(AxisSizeTarget::Cells(9)))
        .field("~N~ame", input())
        .build();

    form.dialog_mut().resolve_within(Rect::new(0, 0, 100, 30));
    assert_eq!(form.dialog().bounds().size, crate::core::Size::new(42, 9));
}

#[test]
fn input_width_is_semantic_sizing_not_manual_placement() {
    let form = dialog("Sizing")
        .form()
        .input_width(12)
        .field("~N~ame", input())
        .build();

    assert!(form.dialog().bounds().size.width >= 19);
}

#[test]
fn retained_layout_text_dsl_preserves_grid_spacers_and_child_options() {
    let spec = parse_ui_spec(
        r#"
        ui {
            grid {
                columns: 2;
                gap: 1;
                child {
                    width: 4, 8, none, 2;
                    visibility: hidden;
                    row: 0;
                    column: 0;
                    column_span: 2;
                    text "Header";
                }
                spacer { size: 2; }
                spacer { minimum: 1; weight: 2; }
            }
        }
        "#,
    )
    .expect("retained layout syntax parses");

    let layout = spec.schema().layout_schema(0).expect("grid schema");
    assert_eq!(layout.direction(), UiLayoutDirection::Grid { columns: 2 });
    assert_eq!(layout.len(), 3);
    assert_eq!(
        layout.child_options()[0].visibility,
        LayoutVisibility::Hidden
    );
    assert_eq!(layout.child_options()[0].column_span, 2);
    assert_eq!(
        layout.child_options()[0].width_constraints,
        Some(AxisConstraints::flexible(4, 8, 2))
    );
    assert_eq!(
        layout.node_specs()[1]
            .layout_spec()
            .and_then(UiLayoutSpec::spacer_hint),
        Some(UiSpacerSpec::Fixed(2))
    );
    assert_eq!(
        layout.node_specs()[2]
            .layout_spec()
            .and_then(UiLayoutSpec::spacer_hint),
        Some(UiSpacerSpec::Weighted {
            minimum: 1,
            weight: 2
        })
    );
}

#[test]
fn retained_layout_text_dsl_rejects_contradictory_spacers() {
    let error = parse_ui_spec(r#"ui { row { spacer { size: 2; weight: 1; } } }"#)
        .expect_err("exact and weighted spacer is contradictory");
    assert!(error.message().contains("cannot combine exact `size`"));
}

#[test]
fn responsive_form_text_dsl_preserves_size_policies_and_margins() {
    let spec = parse_form_spec(
        r#"
        form "Responsive" {
            width: percent(75), minimum(40), maximum(120);
            height: content, minimum(12), maximum(35);
            viewport_margin: 2, 4, 3, 5;
            text name: "~N~ame" = "Ada";
        }
        "#,
    )
    .expect("responsive form parses");
    assert_eq!(
        spec.width_policy_value(),
        Some(
            AxisSizePolicy::new(AxisSizeTarget::Percent(75))
                .with_minimum(40)
                .with_maximum(120)
        )
    );
    assert_eq!(
        spec.height_policy_value(),
        Some(
            AxisSizePolicy::new(AxisSizeTarget::Content)
                .with_minimum(12)
                .with_maximum(35)
        )
    );
    assert_eq!(spec.viewport_margin_value(), LayoutInsets::new(2, 4, 3, 5));
}

#[test]
fn retained_layout_macro_preserves_grid_spacers_and_child_options() {
    let options = LayoutChildOptions::default()
        .with_visibility(LayoutVisibility::Collapsed)
        .in_grid(0, 0)
        .with_span(1, 2)
        .with_width_constraints(AxisConstraints::flexible(2, 6, 1));
    let spec = crate::ui_spec! {
        grid {
            columns: 2,
            gap: 1,
            nodes: {
                child { options: options, node: { text "Header"; } }
                spacer { minimum: 1, weight: 2 }
            }
        }
    };
    let layout = spec.schema().layout_schema(0).expect("grid schema");
    assert_eq!(layout.direction(), UiLayoutDirection::Grid { columns: 2 });
    assert_eq!(layout.child_options()[0], options);
    assert_eq!(
        layout.node_specs()[1]
            .layout_spec()
            .and_then(UiLayoutSpec::spacer_hint),
        Some(UiSpacerSpec::Weighted {
            minimum: 1,
            weight: 2
        })
    );
}
