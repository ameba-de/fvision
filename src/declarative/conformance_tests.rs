use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use super::fvui::{
    ControlFactoryRegistry, ControlRegistry, ControlTypeId, FvuiDispatchOutcome,
    FvuiDocumentRequest, MemorySourceResolver, ModelId, ModelRow, NormalizedNode, ObservableModel,
    PortableType, SourceTable, TreeModelRow, TypeId, UiValue, analyze, compile, parse,
    prepare_fvui,
};
use crate::{core::Rect, widgets::Root};

const FIXTURE_KINDS: [&str; 3] = ["normalized", "invalid", "runtime"];

#[derive(Debug, Clone, PartialEq, Eq)]
struct ManifestEntry {
    id: String,
    kind: String,
    source: String,
    expectation: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ExpectedDiagnostic {
    category: String,
    source: String,
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
}

impl ExpectedDiagnostic {
    fn matches(&self, category: &str, source: &str, span: (usize, usize, usize, usize)) -> bool {
        self.category == category
            && self.source == source
            && (self.line, self.column, self.end_line, self.end_column) == span
    }
}

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data/fvui")
}

fn data_lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source.lines().enumerate().filter_map(|(index, line)| {
        let line = line.trim();
        (!line.is_empty() && !line.starts_with('#')).then_some((index + 1, line))
    })
}

fn parse_manifest(source: &str) -> Vec<ManifestEntry> {
    data_lines(source)
        .map(|(line_number, line)| {
            let columns = line.split('\t').collect::<Vec<_>>();
            assert_eq!(
                columns.len(),
                4,
                "manifest line {line_number} must have four tab-separated columns"
            );
            ManifestEntry {
                id: columns[0].to_string(),
                kind: columns[1].to_string(),
                source: columns[2].to_string(),
                expectation: columns[3].to_string(),
            }
        })
        .collect()
}

fn parse_expected_diagnostics(source: &str) -> Vec<ExpectedDiagnostic> {
    data_lines(source)
        .map(|(line_number, line)| {
            let columns = line.split('\t').collect::<Vec<_>>();
            assert_eq!(
                columns.len(),
                6,
                "diagnostic line {line_number} must have six tab-separated columns"
            );
            let number = |column: usize| {
                columns[column]
                    .parse::<usize>()
                    .unwrap_or_else(|_| panic!("invalid number on diagnostic line {line_number}"))
            };
            ExpectedDiagnostic {
                category: columns[0].to_string(),
                source: columns[1].to_string(),
                line: number(2),
                column: number(3),
                end_line: number(4),
                end_column: number(5),
            }
        })
        .collect()
}

fn files_below(root: &Path, directory: &str) -> BTreeSet<String> {
    let directory_root = root.join(directory);
    fs::read_dir(&directory_root)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", directory_root.display()))
        .map(|entry| entry.expect("fixture directory entry is readable").path())
        .filter(|path| path.is_file())
        .map(|path| {
            path.strip_prefix(root)
                .expect("fixture path is below root")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

#[test]
fn fvui_manifest_is_complete_and_has_no_orphaned_fixtures() {
    let root = fixture_root();
    let manifest = fs::read_to_string(root.join("manifest.tsv")).expect("manifest is readable");
    let entries = parse_manifest(&manifest);
    assert!(!entries.is_empty());

    let mut ids = BTreeSet::new();
    let mut referenced_sources = BTreeSet::new();
    let mut expectations_by_directory = BTreeMap::<String, BTreeSet<String>>::new();
    for entry in &entries {
        assert!(
            ids.insert(entry.id.clone()),
            "duplicate fixture id `{}`",
            entry.id
        );
        assert!(FIXTURE_KINDS.contains(&entry.kind.as_str()));
        assert!(entry.source.starts_with("valid/") || entry.source.starts_with("invalid/"));
        assert!(
            root.join(&entry.source).is_file(),
            "missing source `{}`",
            entry.source
        );
        assert!(
            root.join(&entry.expectation).is_file(),
            "missing expectation `{}`",
            entry.expectation
        );
        referenced_sources.insert(entry.source.clone());
        let directory = entry
            .expectation
            .split_once('/')
            .expect("expectation path has a directory")
            .0
            .to_string();
        expectations_by_directory
            .entry(directory)
            .or_default()
            .insert(entry.expectation.clone());
    }

    let all_sources = files_below(&root, "valid")
        .into_iter()
        .chain(files_below(&root, "invalid"))
        .collect::<BTreeSet<_>>();
    assert_eq!(referenced_sources, all_sources, "orphaned source fixture");

    for directory in ["normalized", "diagnostics", "runtime"] {
        assert_eq!(
            expectations_by_directory
                .remove(directory)
                .unwrap_or_default(),
            files_below(&root, directory),
            "orphaned expectation fixture in {directory}"
        );
    }
    assert!(expectations_by_directory.is_empty());
}

#[test]
fn diagnostic_expectations_compare_category_and_span_not_message_text() {
    let root = fixture_root();
    let manifest = fs::read_to_string(root.join("manifest.tsv")).expect("manifest is readable");
    let invalid_entries = parse_manifest(&manifest)
        .into_iter()
        .filter(|entry| entry.kind == "invalid")
        .collect::<Vec<_>>();

    assert!(!invalid_entries.is_empty());
    for entry in invalid_entries {
        let source = fs::read_to_string(root.join(&entry.expectation))
            .expect("diagnostic fixture is readable");
        let diagnostics = parse_expected_diagnostics(&source);
        assert!(
            !diagnostics.is_empty(),
            "{} has no expected diagnostics",
            entry.expectation
        );
        for diagnostic in diagnostics {
            assert_eq!(diagnostic.source, entry.source);
            assert!(!diagnostic.category.is_empty());
            assert!(diagnostic.line > 0 && diagnostic.column > 0);
            assert!(
                (diagnostic.end_line, diagnostic.end_column)
                    >= (diagnostic.line, diagnostic.column)
            );

            let span = (
                diagnostic.line,
                diagnostic.column,
                diagnostic.end_line,
                diagnostic.end_column,
            );
            assert!(diagnostic.matches(&diagnostic.category, &diagnostic.source, span));
            assert!(!diagnostic.matches("different-message-wording", &diagnostic.source, span));
        }
    }
}

#[test]
fn canonical_syntax_fixtures_parse_with_expected_diagnostics() {
    let root = fixture_root();
    let manifest = fs::read_to_string(root.join("manifest.tsv")).expect("manifest is readable");
    for entry in parse_manifest(&manifest) {
        let text =
            fs::read_to_string(root.join(&entry.source)).expect("fixture source is readable");
        let mut sources = SourceTable::new();
        let source_id = sources.add(entry.source.clone(), text.clone());
        let output = parse(sources.get(source_id).unwrap());
        if entry.kind != "invalid" {
            assert!(
                output.diagnostics.is_empty(),
                "{}: {:?}",
                entry.source,
                output.diagnostics
            );
            continue;
        }

        let frontend = compile(&entry.source, text, &MemorySourceResolver::new());
        let output = analyze(&frontend, &ControlRegistry::standard());
        let expected = fs::read_to_string(root.join(&entry.expectation))
            .expect("diagnostic expectation is readable");
        for diagnostic in parse_expected_diagnostics(&expected) {
            assert!(
                output.diagnostics.iter().any(|actual| {
                    let source = frontend.sources.get(actual.primary.source()).unwrap();
                    let (start, end) = source.span_locations(actual.primary);
                    actual.category.as_str() == diagnostic.category
                        && start.line == diagnostic.line
                        && start.column == diagnostic.column
                        && end.line == diagnostic.end_line
                        && end.column == diagnostic.end_column
                }),
                "missing expected diagnostic {diagnostic:?}; actual: {:?}",
                output
                    .diagnostics
                    .iter()
                    .map(|actual| {
                        let source = frontend.sources.get(actual.primary.source()).unwrap();
                        let (start, end) = source.span_locations(actual.primary);
                        (
                            actual.category.as_str(),
                            source.name(),
                            start.line,
                            start.column,
                            end.line,
                            end.column,
                        )
                    })
                    .collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn canonical_normalized_fixtures_match_the_portable_printer() {
    let root = fixture_root();
    let manifest = fs::read_to_string(root.join("manifest.tsv")).expect("manifest is readable");
    for entry in parse_manifest(&manifest)
        .into_iter()
        .filter(|entry| entry.kind == "normalized")
    {
        let text =
            fs::read_to_string(root.join(&entry.source)).expect("fixture source is readable");
        let frontend = compile(&entry.source, text, &MemorySourceResolver::new());
        let output = analyze(&frontend, &ControlRegistry::standard());
        assert!(
            output.diagnostics.is_empty(),
            "{}: {:?}",
            entry.source,
            output.diagnostics
        );
        let actual = output.document.unwrap().print();
        let expected = fs::read_to_string(root.join(&entry.expectation))
            .expect("normalized expectation is readable");
        assert_eq!(actual.trim(), expected.trim(), "{}", entry.source);
    }
}

fn collect_control_types(nodes: &[NormalizedNode], values: &mut BTreeSet<ControlTypeId>) {
    for node in nodes {
        match node {
            NormalizedNode::Control(control) => {
                values.insert(control.control_type);
                collect_control_types(&control.children, values);
            }
            NormalizedNode::Component(component) => {
                collect_control_types(&component.projected_children, values);
            }
            NormalizedNode::Conditional(conditional) => {
                collect_control_types(&conditional.when_true, values);
                collect_control_types(&conditional.when_false, values);
            }
            NormalizedNode::ChildrenSlot(_) => {}
        }
    }
}

#[test]
fn canonical_control_gallery_covers_every_standard_schema() {
    let root = fixture_root();
    let text = fs::read_to_string(root.join("valid/control-gallery.fvui"))
        .expect("control gallery is readable");
    let frontend = compile(
        "valid/control-gallery.fvui",
        text,
        &MemorySourceResolver::new(),
    );
    let output = analyze(&frontend, &ControlRegistry::standard());
    assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
    let document = output.document.unwrap();
    let mut used = BTreeSet::new();
    collect_control_types(&document.root, &mut used);
    for component in &document.components {
        collect_control_types(&component.nodes, &mut used);
    }
    let expected = document
        .controls
        .iter()
        .filter(|control| !control.custom)
        .map(|control| control.id)
        .collect::<BTreeSet<_>>();
    assert_eq!(used, expected);
}

fn parse_runtime_value(source: &str) -> UiValue {
    match source {
        "true" => UiValue::Bool(true),
        "false" => UiValue::Bool(false),
        value if value.starts_with('"') && value.ends_with('"') => {
            UiValue::String(value[1..value.len() - 1].to_string())
        }
        value => UiValue::Int(value.parse().expect("runtime fixture integer is valid")),
    }
}

fn assert_dispatch_outcome(outcome: FvuiDispatchOutcome, expected: &str) {
    match (outcome, expected) {
        (FvuiDispatchOutcome::Unhandled, "unhandled")
        | (FvuiDispatchOutcome::LocalMutation { changed: true }, "changed")
        | (FvuiDispatchOutcome::LocalMutation { changed: false }, "unchanged")
        | (FvuiDispatchOutcome::Action(_), "action") => {}
        (actual, expected) => panic!("expected dispatch outcome `{expected}`, found {actual:?}"),
    }
}

enum FixtureModel {
    List {
        id: ModelId,
        item_type: TypeId,
        rows: Vec<ModelRow>,
    },
    Tree {
        id: ModelId,
        item_type: TypeId,
        roots: Vec<TreeModelRow>,
    },
}

impl FixtureModel {
    const fn id(&self) -> ModelId {
        match self {
            Self::List { id, .. } | Self::Tree { id, .. } => *id,
        }
    }
}

fn parse_model_header(value: &str) -> (ModelId, TypeId) {
    let (model, item_type) = value
        .split_once('|')
        .expect("model fixture header is model-id|type-id");
    (
        ModelId(model.parse().expect("model id is valid")),
        TypeId(item_type.parse().expect("model item type id is valid")),
    )
}

fn fixture_model_row(item_type: TypeId, value: &str) -> ModelRow {
    let (key, text) = value
        .split_once('|')
        .expect("model row is key|display-text");
    ModelRow::new(UiValue::Record {
        ty: item_type,
        fields: vec![UiValue::String(text.to_string())],
    })
    .with_key(key)
}

fn insert_fixture_tree_row(roots: &mut Vec<TreeModelRow>, path: &[usize], row: TreeModelRow) {
    let (&index, parent) = path.split_last().expect("tree fixture path is non-empty");
    let mut children = roots;
    for segment in parent {
        children = &mut children
            .get_mut(*segment)
            .expect("tree fixture parent exists")
            .children;
    }
    assert!(index <= children.len(), "tree fixture path is contiguous");
    children.insert(index, row);
}

fn parse_path(value: &str) -> Vec<usize> {
    if value == "root" {
        return Vec::new();
    }
    value
        .split('/')
        .map(|segment| segment.parse().expect("tree path segment is valid"))
        .collect()
}

fn is_control_gallery_mount(columns: &[String]) -> bool {
    matches!(columns, [operation, expected]
        if operation == "mount" && expected == "all-standard-control-schemas")
}

#[test]
fn canonical_runtime_fixtures_execute_against_the_retained_runtime() {
    let root_path = fixture_root();
    let manifest =
        fs::read_to_string(root_path.join("manifest.tsv")).expect("manifest is readable");
    for entry in parse_manifest(&manifest)
        .into_iter()
        .filter(|entry| entry.kind == "runtime")
    {
        let source = fs::read_to_string(root_path.join(&entry.source)).expect("source is readable");
        let operations = fs::read_to_string(root_path.join(&entry.expectation))
            .expect("runtime expectation is readable");
        let operation_lines = data_lines(&operations)
            .map(|(line, operation)| {
                (
                    line,
                    operation.split('\t').map(str::to_owned).collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>();
        let mut models = BTreeMap::<String, FixtureModel>::new();
        for (line, columns) in &operation_lines {
            if is_control_gallery_mount(columns) {
                continue;
            }
            assert_eq!(columns.len(), 4, "runtime fixture line {line}");
            match columns[1].as_str() {
                "model-list" => {
                    let (id, item_type) = parse_model_header(&columns[3]);
                    models.insert(
                        columns[2].clone(),
                        FixtureModel::List {
                            id,
                            item_type,
                            rows: Vec::new(),
                        },
                    );
                }
                "model-tree" => {
                    let (id, item_type) = parse_model_header(&columns[3]);
                    models.insert(
                        columns[2].clone(),
                        FixtureModel::Tree {
                            id,
                            item_type,
                            roots: Vec::new(),
                        },
                    );
                }
                "list-row" => {
                    let FixtureModel::List {
                        item_type, rows, ..
                    } = models
                        .get_mut(&columns[2])
                        .expect("list model header precedes its rows")
                    else {
                        panic!("list-row target is not a list model")
                    };
                    rows.push(fixture_model_row(*item_type, &columns[3]));
                }
                "tree-row" => {
                    let FixtureModel::Tree {
                        item_type, roots, ..
                    } = models
                        .get_mut(&columns[2])
                        .expect("tree model header precedes its rows")
                    else {
                        panic!("tree-row target is not a tree model")
                    };
                    let mut parts = columns[3].splitn(3, '|');
                    let path = parse_path(parts.next().expect("tree row has a path"));
                    let key = parts.next().expect("tree row has a key");
                    let text = parts.next().expect("tree row has display text");
                    let row = TreeModelRow::new(UiValue::Record {
                        ty: *item_type,
                        fields: vec![UiValue::String(text.to_string())],
                    })
                    .with_key(key);
                    insert_fixture_tree_row(roots, &path, row);
                }
                _ => {}
            }
        }
        let resolver = MemorySourceResolver::new();
        let controls = ControlRegistry::standard();
        let factories = ControlFactoryRegistry::new();
        let mut request = FvuiDocumentRequest::new(
            entry.source.clone(),
            source,
            &resolver,
            &controls,
            &factories,
        );
        let mut model_ids = BTreeMap::new();
        for (name, model) in models {
            let id = model.id();
            request = request.initial_property(&name, UiValue::Model(id));
            request = request.model(
                id,
                match model {
                    FixtureModel::List {
                        item_type, rows, ..
                    } => ObservableModel::list(PortableType::Record(item_type), rows),
                    FixtureModel::Tree {
                        item_type, roots, ..
                    } => ObservableModel::tree(PortableType::Record(item_type), roots),
                },
            );
            model_ids.insert(name, id);
        }
        let prepared = prepare_fvui(request)
            .unwrap_or_else(|error| panic!("{} failed to prepare: {error}", entry.id));
        let mut root = Root::new(Rect::new(0, 0, 120, 45));
        let mut mounted = prepared.mount(&mut root);

        for (line, columns) in operation_lines {
            if is_control_gallery_mount(&columns) {
                assert!(!mounted.document().controls.is_empty());
                continue;
            }
            assert_eq!(columns.len(), 4, "runtime fixture line {line}");
            let command = columns[1].as_str();
            let target = columns[2].as_str();
            let value = columns[3].as_str();
            match command {
                "model-list" | "list-row" | "model-tree" | "tree-row" => {}
                "set" => {
                    let (component, property) = target
                        .rsplit_once('.')
                        .expect("property target contains a component path");
                    let instance = mounted.component(component).expect("component is mounted");
                    mounted
                        .set_property(&mut root, instance, property, parse_runtime_value(value))
                        .expect("fixture property update succeeds");
                }
                "expect" => {
                    let widget_path = target
                        .strip_suffix(".value")
                        .expect("value expectation names a widget value");
                    let widget = mounted.widget(widget_path).expect("widget path is mounted");
                    assert_eq!(
                        root.input_line_text_value(widget).as_deref(),
                        Some(value.trim_matches('"'))
                    );
                }
                "expect-active" => {
                    let widget = mounted.widget(target).expect("widget path is mounted");
                    assert_eq!(root.is_widget_active(widget), value == "true");
                }
                "expect-property" => {
                    let (component, property) = target
                        .rsplit_once('.')
                        .expect("property target contains a component path");
                    let instance = mounted.component(component).expect("component is mounted");
                    assert_eq!(
                        mounted
                            .read_property(instance, property)
                            .expect("property is host-readable"),
                        &parse_runtime_value(value)
                    );
                }
                "expect-text" => {
                    let widget = mounted.widget(target).expect("text widget is mounted");
                    assert_eq!(
                        root.static_text_value(widget).as_deref(),
                        Some(value.trim_matches('"'))
                    );
                }
                "dispatch" => {
                    let widget = mounted.widget(target).expect("control is mounted");
                    let command = mounted
                        .command_for_control_event(widget, "activated")
                        .expect("control event has an implementation command");
                    let outcome = mounted
                        .dispatch_command(&mut root, command)
                        .expect("local assignment dispatch succeeds");
                    assert_dispatch_outcome(outcome, value);
                }
                "dispatch-event" => {
                    let widget = mounted.widget(target).expect("control is mounted");
                    let (event, expected) = value
                        .split_once('|')
                        .expect("rich event expectation is event|outcome");
                    let outcome = mounted
                        .dispatch_control_event(&mut root, widget, event)
                        .expect("rich event dispatch succeeds");
                    assert_dispatch_outcome(outcome, expected);
                }
                "dispatch-action" => {
                    let (component, action) = target
                        .rsplit_once('.')
                        .expect("action target contains a component path");
                    let instance = mounted.component(component).expect("component is mounted");
                    let command = mounted
                        .command_for_action(instance, action)
                        .expect("action has an implementation command");
                    let outcome = mounted
                        .dispatch_command(&mut root, command)
                        .expect("forwarded action dispatch succeeds");
                    assert_dispatch_outcome(outcome, value);
                }
                "dispatch-error" => {
                    let widget = mounted.widget(target).expect("control is mounted");
                    let command = mounted
                        .command_for_control_event(widget, "activated")
                        .expect("control event has an implementation command");
                    assert_eq!(value, "error");
                    assert!(mounted.dispatch_command(&mut root, command).is_err());
                }
                "dispatch-unknown" => {
                    let outcome = mounted
                        .dispatch_command(&mut root, crate::core::CommandId::new(17))
                        .expect("unknown dispatch does not fail");
                    assert_dispatch_outcome(outcome, value);
                }
                "emit" => {
                    let (component, action) = target
                        .rsplit_once('.')
                        .expect("action target contains a component path");
                    let instance = mounted.component(component).expect("component is mounted");
                    let command = mounted
                        .command_for_action(instance, action)
                        .expect("action has an implementation command");
                    let event = mounted
                        .dispatch_command(&mut root, command)
                        .expect("action dispatch succeeds");
                    let FvuiDispatchOutcome::Action(event) = event else {
                        panic!("command maps to an action");
                    };
                    let expected = value
                        .trim()
                        .strip_prefix('[')
                        .and_then(|value| value.strip_suffix(']'))
                        .expect("action arguments use array syntax")
                        .trim();
                    let expected = if expected.is_empty() {
                        Vec::new()
                    } else {
                        vec![parse_runtime_value(expected)]
                    };
                    assert_eq!(event.arguments, expected);
                }
                "expect-list" => {
                    let widget = mounted.widget(target).expect("list widget is mounted");
                    assert_eq!(
                        root.list_items_value(widget).unwrap(),
                        value.split('|').collect::<Vec<_>>()
                    );
                }
                "list-select" => {
                    let widget = mounted.widget(target).expect("list widget is mounted");
                    assert!(root.set_list_selected_value(widget, value.parse().unwrap()));
                }
                "expect-list-selected" => {
                    let widget = mounted.widget(target).expect("list widget is mounted");
                    assert_eq!(
                        root.list_selected_value(widget),
                        Some(value.parse().unwrap())
                    );
                }
                "list-insert" => {
                    let mut parts = value.splitn(3, '|');
                    let index = parts.next().unwrap().parse().unwrap();
                    let key = parts.next().unwrap();
                    let text = parts.next().unwrap();
                    let id = model_ids[target];
                    let item_type = match mounted.model(id).unwrap().item_type() {
                        PortableType::Record(id) => *id,
                        _ => panic!("fixture list is record-backed"),
                    };
                    mounted
                        .insert_model_row(
                            &mut root,
                            id,
                            index,
                            fixture_model_row(item_type, &format!("{key}|{text}")),
                        )
                        .unwrap();
                }
                "list-move" => {
                    let (from, to) = value.split_once('|').unwrap();
                    mounted
                        .move_model_row(
                            &mut root,
                            model_ids[target],
                            from.parse().unwrap(),
                            to.parse().unwrap(),
                        )
                        .unwrap();
                }
                "tree-select" => {
                    let widget = mounted.widget(target).expect("tree widget is mounted");
                    assert!(root.set_tree_selected_key(widget, value));
                }
                "tree-expand" => {
                    let widget = mounted.widget(target).expect("tree widget is mounted");
                    let (key, expanded) = value.split_once('|').unwrap();
                    assert!(root.set_tree_key_expanded(widget, key, expanded == "true"));
                }
                "tree-insert" => {
                    let mut parts = value.splitn(4, '|');
                    let parent = parse_path(parts.next().unwrap());
                    let index = parts.next().unwrap().parse().unwrap();
                    let key = parts.next().unwrap();
                    let text = parts.next().unwrap();
                    let id = model_ids[target];
                    let item_type = match mounted.model(id).unwrap().item_type() {
                        PortableType::Record(id) => *id,
                        _ => panic!("fixture tree is record-backed"),
                    };
                    mounted
                        .insert_tree_model_row(
                            &mut root,
                            id,
                            parent,
                            index,
                            TreeModelRow::new(UiValue::Record {
                                ty: item_type,
                                fields: vec![UiValue::String(text.to_string())],
                            })
                            .with_key(key),
                        )
                        .unwrap();
                }
                "tree-field" => {
                    let mut parts = value.splitn(3, '|');
                    let path = parse_path(parts.next().unwrap());
                    let field = parts.next().unwrap();
                    let text = parts.next().unwrap();
                    mounted
                        .update_tree_model_field(
                            &mut root,
                            model_ids[target],
                            path,
                            field,
                            UiValue::String(text.to_string()),
                        )
                        .unwrap();
                }
                "tree-move" => {
                    let mut parts = value.split('|');
                    let parent = parse_path(parts.next().unwrap());
                    let from = parts.next().unwrap().parse().unwrap();
                    let to = parts.next().unwrap().parse().unwrap();
                    mounted
                        .move_tree_model_row(&mut root, model_ids[target], parent, from, to)
                        .unwrap();
                }
                "expect-tree-state" => {
                    let widget = mounted.widget(target).expect("tree widget is mounted");
                    let mut parts = value.split('|');
                    let key = parts.next().unwrap();
                    let expanded = parts.next().unwrap() == "true";
                    let selected = parts.next().unwrap();
                    assert_eq!(root.tree_key_expanded_value(widget, key), Some(expanded));
                    assert_eq!(
                        root.tree_selected_key_value(widget).as_deref(),
                        Some(selected)
                    );
                }
                other => panic!("unknown runtime fixture operation `{other}` on line {line}"),
            }
        }
    }
}
