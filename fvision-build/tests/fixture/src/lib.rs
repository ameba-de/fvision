fvision::include_fvui!();

#[cfg(test)]
mod tests {
    use std::{cell::Cell, collections::BTreeMap, fs, path::Path, rc::Rc};

    use fvision::{
        Application, CommandId, Rect,
        declarative::fvui::{
            ChildRule, CompiledFvuiRequest, ControlFactoryRegistry, ControlRegistry, ControlSchema,
            FileSourceResolver, FvuiDispatchOutcome, FvuiDocumentRequest, ModelId, ModelRow,
            NormalizedDocument, NormalizedTypeDecl, ObservableModel, PortableType, SchemaType,
            TypeId, UiValue, UpdateImpact, analyze, compile, prepare_fvui, schema_property,
        },
        driver::MemoryOutputDriver,
        widgets::{StaticText, WidgetNode},
    };

    const MODEL_ID: ModelId = ModelId(41);

    fn fixture_root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    fn fixture_controls() -> ControlRegistry {
        let mut controls = ControlRegistry::standard();
        controls
            .register(
                ControlSchema::custom("fixture.Badge", ChildRule::None).property(
                    "text",
                    schema_property(
                        SchemaType::String,
                        Some(UiValue::String(String::new())),
                        UpdateImpact::MeasureArrange,
                    ),
                ),
            )
            .expect("fixture custom schema registers");
        controls
    }

    fn runtime_document(path: &str, controls: &ControlRegistry) -> NormalizedDocument {
        let source = fs::read_to_string(fixture_root().join(path)).expect("fixture source reads");
        let resolver = FileSourceResolver::new(fixture_root());
        let frontend = compile(path, source, &resolver);
        assert!(
            frontend.diagnostics.is_empty(),
            "{:?}",
            frontend.diagnostics
        );
        let analysis = analyze(&frontend, controls);
        assert!(
            analysis.diagnostics.is_empty(),
            "{:?}",
            analysis.diagnostics
        );
        analysis.document.expect("fixture source normalizes")
    }

    fn row_type(document: &NormalizedDocument) -> TypeId {
        document
            .types
            .iter()
            .find_map(|declaration| match declaration {
                NormalizedTypeDecl::Record { id, name, .. } if name == "RowData" => Some(*id),
                _ => None,
            })
            .expect("RowData type is normalized")
    }

    fn row(item_type: TypeId, text: &str) -> ModelRow {
        ModelRow::new(UiValue::Record {
            ty: item_type,
            fields: vec![UiValue::String(text.into())],
        })
    }

    fn render(application: &Application) -> fvision::Surface {
        let mut output = MemoryOutputDriver::new(application.bounds().size);
        application
            .render_with_output(&mut output)
            .expect("memory rendering succeeds");
        output.surface().expect("surface was rendered").clone()
    }

    #[test]
    fn generated_modules_prepare_and_mount() {
        let prepared = crate::main::prepare().expect("main generated entry prepares");
        assert_eq!(prepared.widget_count(), 1);

        let mut application = Application::new("generated fixture", Rect::new(0, 0, 80, 25));
        let mounted = crate::other_screen::mount(&mut application).expect("other entry mounts");
        assert_eq!(mounted.document().root.len(), 1);
    }

    #[test]
    fn generated_and_runtime_component_defaults_share_order_and_failures() {
        let mut generated_builder = crate::default_order::Ui::builder();
        generated_builder.main().late(10);
        let mut generated_application =
            Application::new("generated defaults", Rect::new(0, 0, 40, 10));
        let generated = generated_builder
            .mount(&mut generated_application)
            .expect("generated defaults prepare");
        assert_eq!(generated.main().late(), 10);
        assert_eq!(generated.main().forward(), 5);
        assert_eq!(generated.main().branch(), 6);
        assert_eq!(generated.main().total(), 11);

        let controls = fixture_controls();
        let source = fs::read_to_string(fixture_root().join("ui/default-order.fvui")).unwrap();
        let resolver = FileSourceResolver::new(fixture_root());
        let factories = ControlFactoryRegistry::new();
        let request = FvuiDocumentRequest::new(
            "ui/default-order.fvui",
            source,
            &resolver,
            &controls,
            &factories,
        )
        .root_property("main", "late", UiValue::Int(10));
        let mut runtime_application = Application::new("runtime defaults", Rect::new(0, 0, 40, 10));
        let runtime = prepare_fvui(request)
            .expect("runtime defaults prepare")
            .mount(runtime_application.root_mut());
        let main = runtime.component("main").unwrap();
        assert_eq!(
            runtime.read_property(main, "late").unwrap(),
            &UiValue::Int(10)
        );
        assert_eq!(
            runtime.read_property(main, "forward").unwrap(),
            &UiValue::Int(5)
        );
        assert_eq!(
            runtime.read_property(main, "branch").unwrap(),
            &UiValue::Int(6)
        );
        assert_eq!(
            runtime.read_property(main, "total").unwrap(),
            &UiValue::Int(11)
        );

        assert!(crate::default_failure::prepare().is_err());
        let source = fs::read_to_string(fixture_root().join("ui/default-failure.fvui")).unwrap();
        let resolver = FileSourceResolver::new(fixture_root());
        let factories = ControlFactoryRegistry::new();
        let request = FvuiDocumentRequest::new(
            "ui/default-failure.fvui",
            source,
            &resolver,
            &controls,
            &factories,
        );
        assert!(prepare_fvui(request).is_err());
    }

    #[test]
    fn generated_document_contains_no_runtime_source_compilation() {
        let generated = crate::main::__document();
        assert_eq!(generated.version, 1);
        assert_eq!(generated.root.len(), 1);
        assert_eq!(generated.components.len(), 2);
    }

    #[test]
    fn generated_typed_entry_covers_properties_actions_and_models() {
        let mut builder = crate::main::Ui::builder();
        let rows = {
            let mut main = builder.main();
            main.page(2);
            main.rows_model(crate::main::Model::list([crate::main::ModelRow::new(
                crate::main::RowData {
                    text: "Alpha".into(),
                },
            )
            .with_key("alpha")]))
        };

        let mut application = Application::new("typed", Rect::new(0, 0, 80, 25));
        let mut ui = builder.mount(&mut application).expect("typed entry mounts");
        assert_eq!(ui.main().page(), 2);
        assert_eq!(ui.main().rows(), rows);
        assert!(
            ui.main_mut()
                .set_page(&mut application, 3)
                .expect("typed setter updates")
        );
        assert!(
            !ui.main_mut()
                .set_page(&mut application, 3)
                .expect("unchanged typed setter succeeds")
        );

        let callback_page = Rc::new(Cell::new(-1));
        let callback_target = Rc::clone(&callback_page);
        ui.main_mut()
            .on_accepted(move |page| callback_target.set(page))
            .expect("typed callback registers");
        let main_instance = ui.as_mounted().component("main").unwrap();
        let command = ui
            .as_mounted()
            .command_for_action(main_instance, "accepted")
            .unwrap();
        assert_eq!(
            ui.dispatch_command(&mut application, command).unwrap(),
            crate::main::DispatchOutcome::Action(crate::main::Action::MainAccepted { page: 3 })
        );
        assert_eq!(callback_page.get(), 3);

        let next = ui.as_mounted().widget("main.next").unwrap();
        let next_command = ui
            .as_mounted()
            .command_for_control_event(next, "activated")
            .unwrap();
        assert_eq!(
            ui.dispatch_command(&mut application, next_command).unwrap(),
            crate::main::DispatchOutcome::LocalMutation { changed: true }
        );
        assert_eq!(
            ui.dispatch_command(&mut application, CommandId::new(u32::MAX))
                .unwrap(),
            crate::main::DispatchOutcome::Unhandled
        );

        ui.list_model_mut(&mut application, rows)
            .unwrap()
            .insert(
                1,
                crate::main::ModelRow::new(crate::main::RowData {
                    text: "Beta".into(),
                }),
            )
            .unwrap();
        assert_eq!(ui.as_mounted().model(rows.raw_id()).unwrap().revision(), 1);
    }

    #[test]
    fn generated_boundary_types_multiple_roots_and_shared_models_work() {
        use crate::typed_boundary::{
            Action, Details, DispatchOutcome, Entry, Mode, Model, ModelRow, TreeRow, Ui,
        };

        let alpha = Entry {
            text: "Alpha".into(),
            mode: Mode::Compact,
            details: Details {
                label: "first".into(),
                count: Some(1),
            },
        };
        let mut builder = Ui::builder();
        let shared = builder.register_model(Model::list([ModelRow::new(alpha.clone())]));
        let tree = builder.register_model(Model::tree([TreeRow::new(alpha.clone())
            .with_key("root")
            .with_expanded(false)
            .with_children([TreeRow::new(alpha.clone()).with_key("child")])]));
        let details = Details {
            label: "host".into(),
            count: None,
        };
        builder
            .primary()
            .page(4)
            .note(Some("note".into()))
            .mode(Mode::Detailed)
            .details(details.clone())
            .rows(shared);
        builder
            .secondary()
            .title("Second".into())
            .details(details.clone())
            .rows(shared);

        let mut application = Application::new("boundary", Rect::new(0, 0, 100, 35));
        let mut ui = builder.mount(&mut application).unwrap();
        assert_eq!(ui.primary().page(), 4);
        assert_eq!(ui.primary().note(), Some("note".into()));
        assert_eq!(ui.primary().mode(), Mode::Detailed);
        assert_eq!(ui.primary().details(), details);
        assert_eq!(ui.primary().rows(), ui.secondary().rows());
        assert!(ui.primary().valid());

        let callback_page = Rc::new(Cell::new(-1));
        let callback_target = Rc::clone(&callback_page);
        ui.primary_mut()
            .on_accepted(move |page, note, mode, details| {
                assert_eq!(note.as_deref(), Some("note"));
                assert_eq!(mode, Mode::Detailed);
                assert_eq!(details.label, "host");
                callback_target.set(page);
            })
            .unwrap();
        let primary = ui.as_mounted().component("primary").unwrap();
        let command = ui
            .as_mounted()
            .command_for_action(primary, "accepted")
            .unwrap();
        assert_eq!(
            ui.dispatch_command(&mut application, command).unwrap(),
            DispatchOutcome::Action(Action::PrimaryAccepted {
                page: 4,
                note: Some("note".into()),
                mode: Mode::Detailed,
                details: Details {
                    label: "host".into(),
                    count: None,
                },
            })
        );
        assert_eq!(callback_page.get(), 4);

        let previous = ui
            .list_model_mut(&mut application, shared)
            .unwrap()
            .set_text(0, "Renamed".into())
            .unwrap();
        assert_eq!(previous, "Alpha");
        {
            let mut tree_model = ui.tree_model_mut(&mut application, tree).unwrap();
            tree_model.insert(vec![], 1, TreeRow::new(alpha)).unwrap();
            assert!(!tree_model.set_expanded(vec![0], true).unwrap());
            assert_eq!(
                tree_model
                    .set_key(vec![0, 0], Some("renamed-child".into()))
                    .unwrap(),
                Some("child".into())
            );
        }
        assert_eq!(
            ui.list_model_mut(&mut application, shared)
                .unwrap()
                .set_key(0, Some("renamed".into()))
                .unwrap(),
            None
        );
        assert!(ui.list_model_mut(&mut application, tree).is_err());
        assert!(ui.tree_model_mut(&mut application, shared).is_err());
    }

    #[test]
    fn generated_document_exactly_matches_runtime_normalization() {
        let controls = fixture_controls();
        assert_eq!(
            crate::main::__document(),
            runtime_document("ui/main.fvui", &controls)
        );
        assert_eq!(
            crate::other_screen::__document(),
            runtime_document("ui/other-screen.fvui", &controls)
        );
    }

    #[test]
    fn generated_and_runtime_mounts_have_transition_and_rendering_parity() {
        let controls = fixture_controls();
        let factories = ControlFactoryRegistry::new();
        let document = runtime_document("ui/main.fvui", &controls);
        let item_type = row_type(&document);
        let initial_rows = vec![row(item_type, "Alpha")];

        let mut generated_app = Application::new("generated", Rect::new(0, 0, 80, 25));
        let mut generated = crate::main::mount_with(
            &mut generated_app,
            CompiledFvuiRequest::new()
                .initial_property("main.rows", UiValue::Model(MODEL_ID))
                .model(
                    MODEL_ID,
                    ObservableModel::list(PortableType::Record(item_type), initial_rows.clone()),
                ),
        )
        .expect("generated document mounts");

        let source = fs::read_to_string(fixture_root().join("ui/main.fvui")).unwrap();
        let resolver = FileSourceResolver::new(fixture_root());
        let mut runtime_app = Application::new("runtime", Rect::new(0, 0, 80, 25));
        let request =
            FvuiDocumentRequest::new("ui/main.fvui", source, &resolver, &controls, &factories)
                .initial_property("main.rows", UiValue::Model(MODEL_ID))
                .model(
                    MODEL_ID,
                    ObservableModel::list(PortableType::Record(item_type), initial_rows),
                );
        let mut runtime = prepare_fvui(request)
            .expect("runtime document prepares")
            .mount(runtime_app.root_mut());

        assert_eq!(generated.document(), runtime.document());
        assert_eq!(render(&generated_app), render(&runtime_app));

        let generated_main = generated.component("main").unwrap();
        let runtime_main = runtime.component("main").unwrap();
        assert_eq!(
            generated
                .set_property(
                    generated_app.root_mut(),
                    generated_main,
                    "page",
                    UiValue::Int(2),
                )
                .unwrap(),
            runtime
                .set_property(
                    runtime_app.root_mut(),
                    runtime_main,
                    "page",
                    UiValue::Int(2),
                )
                .unwrap()
        );
        assert_eq!(render(&generated_app), render(&runtime_app));

        let generated_next = generated.widget("main.next").unwrap();
        let runtime_next = runtime.widget("main.next").unwrap();
        let generated_next_command = generated
            .command_for_control_event(generated_next, "activated")
            .unwrap();
        let runtime_next_command = runtime
            .command_for_control_event(runtime_next, "activated")
            .unwrap();
        assert_eq!(
            generated
                .as_mounted_mut()
                .dispatch_command(generated_app.root_mut(), generated_next_command)
                .unwrap(),
            runtime
                .dispatch_command(runtime_app.root_mut(), runtime_next_command)
                .unwrap()
        );

        let generated_picker = generated.widget("main.picker").unwrap();
        let runtime_picker = runtime.widget("main.picker").unwrap();
        assert_eq!(
            generated
                .as_mounted_mut()
                .dispatch_control_event(generated_app.root_mut(), generated_picker, "changed")
                .unwrap(),
            runtime
                .dispatch_control_event(runtime_app.root_mut(), runtime_picker, "changed")
                .unwrap()
        );

        let generated_accept = generated
            .command_for_action(generated_main, "accepted")
            .unwrap();
        let runtime_accept = runtime
            .command_for_action(runtime_main, "accepted")
            .unwrap();
        assert_eq!(
            generated
                .as_mounted_mut()
                .dispatch_command(generated_app.root_mut(), generated_accept)
                .unwrap(),
            runtime
                .dispatch_command(runtime_app.root_mut(), runtime_accept)
                .unwrap()
        );
        assert_eq!(
            generated
                .as_mounted_mut()
                .dispatch_command(generated_app.root_mut(), CommandId::new(u32::MAX))
                .unwrap(),
            FvuiDispatchOutcome::Unhandled
        );
        assert_eq!(
            runtime
                .dispatch_command(runtime_app.root_mut(), CommandId::new(u32::MAX))
                .unwrap(),
            FvuiDispatchOutcome::Unhandled
        );

        let beta = row(item_type, "Beta");
        generated
            .insert_model_row(generated_app.root_mut(), MODEL_ID, 1, beta.clone())
            .unwrap();
        runtime
            .insert_model_row(runtime_app.root_mut(), MODEL_ID, 1, beta)
            .unwrap();
        assert_eq!(generated.model(MODEL_ID), runtime.model(MODEL_ID));
        assert_eq!(
            generated.read_property(generated_main, "page").unwrap(),
            runtime.read_property(runtime_main, "page").unwrap()
        );
        assert_eq!(render(&generated_app), render(&runtime_app));
    }

    #[test]
    fn generated_custom_control_uses_runtime_factory_injection() {
        assert!(crate::custom::prepare().is_err());

        let mut factories = ControlFactoryRegistry::new();
        factories
            .register(
                "fixture.Badge",
                |id, values: &BTreeMap<String, UiValue>, _| {
                    let text = match values.get("text") {
                        Some(UiValue::String(value)) => value.clone(),
                        _ => String::new(),
                    };
                    Ok(WidgetNode::from(StaticText::new(id, text)))
                },
            )
            .unwrap();
        let prepared = crate::custom::prepare_with(CompiledFvuiRequest::new().factories(factories))
            .expect("configured native factory lowers generated custom control");
        assert_eq!(prepared.widget_count(), 1);
    }
}
