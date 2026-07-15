fvision::include_fvui!();

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, fs, path::Path};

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
    fn generated_document_contains_no_runtime_source_compilation() {
        let generated = crate::main::__document();
        assert_eq!(generated.version, 1);
        assert_eq!(generated.root.len(), 1);
        assert_eq!(generated.components.len(), 2);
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
                .dispatch_command(generated_app.root_mut(), generated_accept)
                .unwrap(),
            runtime
                .dispatch_command(runtime_app.root_mut(), runtime_accept)
                .unwrap()
        );
        assert_eq!(
            generated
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
