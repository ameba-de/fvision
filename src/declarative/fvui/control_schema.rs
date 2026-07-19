use std::{collections::BTreeMap, error::Error, fmt};

use super::UiValue;

/// Portable property type expected by a control schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaType {
    Bool,
    Int,
    String,
    Named(String),
    Optional(Box<SchemaType>),
    Model(Box<SchemaType>),
    Array(Box<SchemaType>),
}

/// Runtime work required after a bound property changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UpdateImpact {
    Paint,
    MeasureArrange,
    FocusInput,
    Model,
    Structure,
}

/// Child-shape contract for a portable control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildRule {
    None,
    Any,
    ExactlyOne,
    TabPages,
    MenuItems,
    StatusItems,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertySchema {
    pub ty: SchemaType,
    pub default: Option<UiValue>,
    pub bindable: bool,
    pub two_way: bool,
    pub impact: UpdateImpact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventSchema {
    pub arguments: Vec<SchemaType>,
}

/// Language-neutral schema of one standard or custom control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlSchema {
    pub name: String,
    pub aliases: Vec<String>,
    pub properties: BTreeMap<String, PropertySchema>,
    pub events: BTreeMap<String, EventSchema>,
    pub children: ChildRule,
    pub custom: bool,
}

impl ControlSchema {
    #[must_use]
    pub fn custom(name: impl Into<String>, children: ChildRule) -> Self {
        Self {
            name: name.into(),
            aliases: Vec::new(),
            properties: common_properties(),
            events: BTreeMap::new(),
            children,
            custom: true,
        }
    }

    #[must_use]
    pub fn alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    #[must_use]
    pub fn property(mut self, name: impl Into<String>, schema: PropertySchema) -> Self {
        self.properties.insert(name.into(), schema);
        self
    }

    #[must_use]
    pub fn event(mut self, name: impl Into<String>, arguments: Vec<SchemaType>) -> Self {
        self.events.insert(name.into(), EventSchema { arguments });
        self
    }
}

/// Standard plus host-extension control schemas.
#[derive(Debug, Clone)]
pub struct ControlRegistry {
    schemas: BTreeMap<String, ControlSchema>,
    canonical_names: BTreeMap<String, String>,
}

impl Default for ControlRegistry {
    fn default() -> Self {
        Self::standard()
    }
}

impl ControlRegistry {
    #[must_use]
    pub fn standard() -> Self {
        let mut registry = Self {
            schemas: BTreeMap::new(),
            canonical_names: BTreeMap::new(),
        };
        for schema in standard_schemas() {
            registry.insert_unchecked(schema);
        }
        registry
    }

    pub fn register(&mut self, schema: ControlSchema) -> Result<(), SchemaRegistryError> {
        if !schema.custom || !schema.name.contains('.') {
            return Err(SchemaRegistryError::CustomNameMustBeNamespaced(schema.name));
        }
        if self.resolve(&schema.name).is_some() {
            return Err(SchemaRegistryError::DuplicateName(schema.name));
        }
        for alias in &schema.aliases {
            if self.resolve(alias).is_some() {
                return Err(SchemaRegistryError::DuplicateName(alias.clone()));
            }
        }
        self.insert_unchecked(schema);
        Ok(())
    }

    #[must_use]
    pub fn resolve(&self, name: &str) -> Option<&ControlSchema> {
        let canonical = self.canonical_names.get(name)?;
        self.schemas.get(canonical)
    }

    pub fn iter(&self) -> impl Iterator<Item = &ControlSchema> {
        self.schemas.values()
    }

    fn insert_unchecked(&mut self, schema: ControlSchema) {
        let name = schema.name.clone();
        self.canonical_names.insert(name.clone(), name.clone());
        for alias in &schema.aliases {
            self.canonical_names.insert(alias.clone(), name.clone());
        }
        self.schemas.insert(name, schema);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaRegistryError {
    CustomNameMustBeNamespaced(String),
    DuplicateName(String),
}

impl fmt::Display for SchemaRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CustomNameMustBeNamespaced(name) => {
                write!(
                    formatter,
                    "custom control `{name}` must use a dotted namespace"
                )
            }
            Self::DuplicateName(name) => write!(formatter, "duplicate control name `{name}`"),
        }
    }
}

impl Error for SchemaRegistryError {}

#[must_use]
pub fn schema_property(
    ty: SchemaType,
    default: Option<UiValue>,
    impact: UpdateImpact,
) -> PropertySchema {
    PropertySchema {
        ty,
        default,
        bindable: false,
        two_way: false,
        impact,
    }
}

fn bindable(mut property: PropertySchema) -> PropertySchema {
    property.bindable = true;
    property
}

fn two_way(mut property: PropertySchema) -> PropertySchema {
    property.bindable = true;
    property.two_way = true;
    property
}

fn common_properties() -> BTreeMap<String, PropertySchema> {
    let mut values = BTreeMap::new();
    values.insert(
        "help".into(),
        schema_property(
            SchemaType::Int,
            Some(UiValue::Int(0)),
            UpdateImpact::FocusInput,
        ),
    );
    values.insert(
        "enabled".into(),
        schema_property(
            SchemaType::Bool,
            Some(UiValue::Bool(true)),
            UpdateImpact::FocusInput,
        ),
    );
    values.insert(
        "visible".into(),
        bindable(schema_property(
            SchemaType::Named("Visibility".into()),
            None,
            UpdateImpact::Structure,
        )),
    );
    for name in ["width", "height"] {
        values.insert(
            name.into(),
            bindable(schema_property(
                SchemaType::Optional(Box::new(SchemaType::Int)),
                Some(UiValue::Optional(None)),
                UpdateImpact::MeasureArrange,
            )),
        );
    }
    for name in ["min_width", "max_width", "min_height", "max_height"] {
        values.insert(
            name.into(),
            bindable(schema_property(
                SchemaType::Optional(Box::new(SchemaType::Int)),
                Some(UiValue::Optional(None)),
                UpdateImpact::MeasureArrange,
            )),
        );
    }
    for name in ["width_stretch", "height_stretch"] {
        values.insert(
            name.into(),
            bindable(integer(0, UpdateImpact::MeasureArrange)),
        );
    }
    for name in ["grid_row", "grid_column", "row_span", "column_span"] {
        values.insert(
            name.into(),
            bindable(schema_property(
                SchemaType::Int,
                Some(UiValue::Int(if name.ends_with("span") { 1 } else { 0 })),
                UpdateImpact::MeasureArrange,
            )),
        );
    }
    values
}

fn standard(name: &str, children: ChildRule) -> ControlSchema {
    ControlSchema {
        name: name.into(),
        aliases: Vec::new(),
        properties: common_properties(),
        events: BTreeMap::new(),
        children,
        custom: false,
    }
}

fn text() -> PropertySchema {
    schema_property(
        SchemaType::String,
        Some(UiValue::String(String::new())),
        UpdateImpact::MeasureArrange,
    )
}

fn integer(default: i64, impact: UpdateImpact) -> PropertySchema {
    schema_property(SchemaType::Int, Some(UiValue::Int(default)), impact)
}

fn boolean(default: bool, impact: UpdateImpact) -> PropertySchema {
    schema_property(SchemaType::Bool, Some(UiValue::Bool(default)), impact)
}

fn standard_schemas() -> Vec<ControlSchema> {
    let mut values = Vec::new();
    for name in ["Row", "Column"] {
        values.push(
            standard(name, ChildRule::Any)
                .property("gap", integer(0, UpdateImpact::MeasureArrange))
                .property("padding", integer(0, UpdateImpact::MeasureArrange))
                .property(
                    "align",
                    schema_property(
                        SchemaType::Named("Alignment".into()),
                        None,
                        UpdateImpact::MeasureArrange,
                    ),
                ),
        );
    }
    values.push(
        standard("Grid", ChildRule::Any)
            .property("columns", integer(1, UpdateImpact::MeasureArrange))
            .property("gap", integer(0, UpdateImpact::MeasureArrange))
            .property("padding", integer(0, UpdateImpact::MeasureArrange)),
    );
    values.push(
        standard("Spacer", ChildRule::None)
            .property("size", integer(0, UpdateImpact::MeasureArrange))
            .property("minimum", integer(0, UpdateImpact::MeasureArrange))
            .property("weight", integer(0, UpdateImpact::MeasureArrange)),
    );
    values.push(standard("BorderBox", ChildRule::Any).property(
        "border",
        schema_property(
            SchemaType::Named("BorderStyle".into()),
            None,
            UpdateImpact::MeasureArrange,
        ),
    ));
    for name in ["Window", "Dialog"] {
        values.push(
            standard(name, ChildRule::ExactlyOne)
                .property("title", bindable(text()))
                .property(
                    "width_target",
                    schema_property(
                        SchemaType::Named("SizeTarget".into()),
                        None,
                        UpdateImpact::MeasureArrange,
                    ),
                )
                .property(
                    "height_target",
                    schema_property(
                        SchemaType::Named("SizeTarget".into()),
                        None,
                        UpdateImpact::MeasureArrange,
                    ),
                )
                .property("viewport_margin", integer(1, UpdateImpact::MeasureArrange))
                .property("resizable", boolean(true, UpdateImpact::FocusInput)),
        );
    }
    values.push(standard("Section", ChildRule::ExactlyOne).property("title", text()));
    for name in [
        "Text",
        "Label",
        "ColoredText",
        "StatusText",
        "AppStatusText",
    ] {
        values.push(standard(name, ChildRule::None).property("text", bindable(text())));
    }
    values.push(standard("ParamText", ChildRule::None).property("template", text()));
    values.push(standard("Indicator", ChildRule::None));
    for name in ["Button", "BrowseButton", "CommandIcon"] {
        values.push(
            standard(name, ChildRule::None)
                .property("text", bindable(text()))
                .property("enabled", bindable(boolean(true, UpdateImpact::FocusInput)))
                .event("activated", Vec::new()),
        );
    }
    for name in ["TextInput", "BrowseInput", "FilterInput"] {
        values.push(
            standard(name, ChildRule::None)
                .property(
                    "value",
                    two_way(schema_property(
                        SchemaType::String,
                        Some(UiValue::String(String::new())),
                        UpdateImpact::Paint,
                    )),
                )
                .property("maximum", integer(i64::MAX, UpdateImpact::FocusInput))
                .event("changed", vec![SchemaType::String]),
        );
    }
    values.push(
        standard("IntegerInput", ChildRule::None)
            .property("value", two_way(integer(0, UpdateImpact::Paint)))
            .property("minimum", integer(i64::MIN, UpdateImpact::FocusInput))
            .property("maximum", integer(i64::MAX, UpdateImpact::FocusInput))
            .event("changed", vec![SchemaType::Int]),
    );
    values.push(standard("HistoryTrigger", ChildRule::None).event("activated", Vec::new()));
    for name in ["DropDown", "RadioGroup", "CheckGroup", "MultiCheckGroup"] {
        values.push(
            standard(name, ChildRule::None)
                .property(
                    "model",
                    schema_property(
                        SchemaType::Array(Box::new(SchemaType::String)),
                        None,
                        UpdateImpact::Model,
                    ),
                )
                .property("selected", two_way(integer(0, UpdateImpact::Paint)))
                .event("selected", vec![SchemaType::Int])
                .event("changed", vec![SchemaType::Int]),
        );
    }
    for name in ["CommandRadioGroup", "CommandCheckGroup"] {
        values.push(standard(name, ChildRule::None).event("changed", vec![SchemaType::Int]));
    }
    for name in ["Editor", "FileEditor"] {
        values.push(
            standard(name, ChildRule::None)
                .property(
                    "text",
                    bindable(schema_property(
                        SchemaType::String,
                        Some(UiValue::String(String::new())),
                        UpdateImpact::Paint,
                    )),
                )
                .property("read_only", boolean(false, UpdateImpact::FocusInput))
                .event("changed", vec![SchemaType::String]),
        );
    }
    values.push(standard("EditorWindow", ChildRule::ExactlyOne));
    for name in ["List", "EditList", "Tree"] {
        let selected = if name == "Tree" {
            bindable(integer(0, UpdateImpact::Paint))
        } else {
            two_way(integer(0, UpdateImpact::Paint))
        };
        values.push(
            standard(name, ChildRule::None)
                .property(
                    "model",
                    bindable(schema_property(
                        SchemaType::Model(Box::new(SchemaType::Named("record".into()))),
                        None,
                        UpdateImpact::Model,
                    )),
                )
                .property("text_field", text())
                .property("selected", selected)
                .event("selected", vec![SchemaType::Int]),
        );
    }
    for name in [
        "Progress",
        "Gauge",
        "PercentGauge",
        "BarGauge",
        "ArrowGauge",
    ] {
        values.push(
            standard(name, ChildRule::None)
                .property("minimum", integer(0, UpdateImpact::Paint))
                .property("maximum", integer(100, UpdateImpact::Paint))
                .property("value", bindable(integer(0, UpdateImpact::Paint))),
        );
    }
    values.push(
        standard("SpinnerGauge", ChildRule::None)
            .property("value", bindable(integer(0, UpdateImpact::Paint)))
            .property("running", boolean(false, UpdateImpact::Paint)),
    );
    values.push(standard("ScrollArea", ChildRule::ExactlyOne));
    values.push(standard("Scroller", ChildRule::ExactlyOne));
    values.push(
        standard("Tabs", ChildRule::TabPages)
            .property("active", bindable(integer(0, UpdateImpact::Structure)))
            .event("changed", vec![SchemaType::Int]),
    );
    values.push(
        standard("Notebook", ChildRule::TabPages)
            .property("active", bindable(integer(0, UpdateImpact::Structure))),
    );
    values.push(standard("TabPage", ChildRule::ExactlyOne).property("title", text()));
    values.push(standard("MenuBar", ChildRule::MenuItems));
    values.push(standard("Menu", ChildRule::MenuItems).property("text", text()));
    values.push(
        standard("MenuItem", ChildRule::None)
            .property("text", text())
            .event("activated", Vec::new()),
    );
    values.push(standard("StatusLine", ChildRule::StatusItems));
    values.push(
        standard("StatusItem", ChildRule::None)
            .property("text", text())
            .event("activated", Vec::new()),
    );
    values.push(standard("Clock", ChildRule::None));
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_catalog_has_unique_resolvable_names() {
        let registry = ControlRegistry::standard();
        assert!(registry.iter().count() >= 40);
        for schema in registry.iter() {
            assert_eq!(registry.resolve(&schema.name), Some(schema));
            assert!(schema.properties.contains_key("enabled"));
            assert!(schema.properties.contains_key("visible"));
        }
    }

    #[test]
    fn custom_controls_require_namespaces_and_no_conflicts() {
        let mut registry = ControlRegistry::standard();
        assert!(matches!(
            registry.register(ControlSchema::custom("Sparkline", ChildRule::None)),
            Err(SchemaRegistryError::CustomNameMustBeNamespaced(_))
        ));
        registry
            .register(ControlSchema::custom("acme.Sparkline", ChildRule::None))
            .unwrap();
        assert!(matches!(
            registry.register(ControlSchema::custom("acme.Sparkline", ChildRule::None)),
            Err(SchemaRegistryError::DuplicateName(_))
        ));
    }
}
