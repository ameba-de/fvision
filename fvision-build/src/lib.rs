//! Cargo build-time translation for portable FVision `.fvui` documents.
//!
//! Add matching runtime and build dependencies:
//!
//! ```toml
//! [dependencies]
//! fvision = "0.1"
//!
//! [build-dependencies]
//! fvision-build = "0.1"
//! ```
//!
//! Compile one or more external entry files from `build.rs`:
//!
//! ```no_run
//! fvision_build::CompilerConfiguration::new()
//!     .entry("ui/main.fvui")
//!     .named_entry("ui/preferences.fvui", "preferences_ui")
//!     .compile()
//!     .expect(".fvui build succeeds");
//! ```
//!
//! Then include and mount the generated modules from ordinary Rust:
//!
//! ```ignore
//! fvision::include_fvui!();
//! let mut builder = main::Ui::builder();
//! builder.main().title("Account".into());
//! let mut ui = builder.mount(&mut application)?;
//! ui.main_mut().set_title(&mut application, "Settings".into())?;
//! ```
//!
//! Paths are rooted at `CARGO_MANIFEST_DIR`. By default, a file stem becomes a
//! snake-case Rust module (`account-settings.fvui` becomes
//! `account_settings`); [`CompilerConfiguration::named_entry`] supplies an
//! explicit portable Rust identifier. Final name collisions fail the build.
//!
//! Translation uses the canonical parser, resolver, schemas, and normalized
//! model. Diagnostics retain original file, line, column, category, and
//! related spans. Cargo tracks entries, transitive imports, and safely
//! resolvable missing imports. Output is published atomically only after every
//! configured entry succeeds.
//!
//! Generated modules expose typed `UiBuilder`, `PreparedUi`, `Ui`, direct-root
//! component views, portable records/enums, observable models, callbacks, and
//! dispatch outcomes. `prepare`, `prepare_with`, `mount`, and `mount_with`
//! return typed wrappers. Explicit `prepare_raw[_with]` and `mount_raw[_with]`
//! operations retain the reflective `PreparedFvui`/`MountedFvui` boundary, and
//! `Ui::as_mounted[_mut]` provides an advanced escape hatch after typed mount.
//!
//! Runtime loading remains independent and can coexist with generated entries
//! through `prepare_fvui_file`, `prepare_fvui_text`, and `Application::push_fvui`.

mod codegen;

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fmt, fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

pub use fvision::declarative::fvui::{
    ChildRule, ControlSchema, PropertySchema, SchemaType, UiValue, UpdateImpact, schema_property,
};

use fvision::declarative::fvui::{
    ControlRegistry, Diagnostic, DiagnosticSeverity, FileSourceResolver, FrontendOutput,
    NormalizedDocument, SchemaRegistryError, SourceTable, analyze, compile as compile_frontend,
};

pub(crate) use codegen::{emit_document, emit_entry_module};

const GENERATED_FILE_STEM: &str = "fvision_fvui";
const GENERATED_ENV: &str = "FVISION_FVUI_GENERATED";

/// One external `.fvui` entry and its optional generated Rust module name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    path: PathBuf,
    module_name: Option<String>,
}

impl Entry {
    /// Creates an entry whose generated module name is derived from its file stem.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            module_name: None,
        }
    }

    /// Overrides the generated module with a portable Rust identifier.
    #[must_use]
    pub fn module_name(mut self, name: impl Into<String>) -> Self {
        self.module_name = Some(name.into());
        self
    }
}

/// Build-time `.fvui` compiler configuration.
#[derive(Debug, Clone)]
pub struct CompilerConfiguration {
    entries: Vec<Entry>,
    controls: ControlRegistry,
}

impl Default for CompilerConfiguration {
    fn default() -> Self {
        Self::new()
    }
}

impl CompilerConfiguration {
    /// Starts with standard FVision control schemas and no entry files.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            controls: ControlRegistry::standard(),
        }
    }

    /// Adds an entry with a module name derived from its file stem.
    pub fn entry(&mut self, path: impl Into<PathBuf>) -> &mut Self {
        self.entries.push(Entry::new(path));
        self
    }

    /// Adds an entry with an explicit generated module name.
    pub fn named_entry(
        &mut self,
        path: impl Into<PathBuf>,
        module_name: impl Into<String>,
    ) -> &mut Self {
        self.entries.push(Entry::new(path).module_name(module_name));
        self
    }

    /// Adds a fully configured entry.
    pub fn add_entry(&mut self, entry: Entry) -> &mut Self {
        self.entries.push(entry);
        self
    }

    /// Registers a portable custom-control schema for build-time validation.
    pub fn register_control(&mut self, schema: ControlSchema) -> Result<&mut Self, CompileError> {
        self.controls
            .register(schema)
            .map_err(CompileError::schema)?;
        Ok(self)
    }

    /// Compiles all configured entries using Cargo's build-script environment.
    pub fn compile(&self) -> Result<(), CompileError> {
        let manifest_dir = required_directory("CARGO_MANIFEST_DIR")?;
        let out_dir = required_directory("OUT_DIR")?;
        let mut emit = |directive: &str| println!("{directive}");
        let output = compile_in(self, &manifest_dir, &out_dir, &mut emit)?;
        debug_assert!(output.path.exists());
        debug_assert!(!output.source.is_empty());
        Ok(())
    }
}

/// Compiles one `.fvui` entry with the default build configuration.
pub fn compile(path: impl Into<PathBuf>) -> Result<(), CompileError> {
    let mut configuration = CompilerConfiguration::new();
    configuration.entry(path);
    configuration.compile()
}

/// Compiles several `.fvui` entries into one generated include file.
pub fn compile_many<I, P>(paths: I) -> Result<(), CompileError>
where
    I: IntoIterator<Item = P>,
    P: Into<PathBuf>,
{
    let mut configuration = CompilerConfiguration::new();
    for path in paths {
        configuration.entry(path);
    }
    configuration.compile()
}

/// Error returned when build-time translation cannot produce a complete output.
#[derive(Debug)]
pub struct CompileError {
    message: String,
}

impl CompileError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    fn schema(error: SchemaRegistryError) -> Self {
        Self::new(format!("invalid custom control schema: {error}"))
    }
}

impl fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for CompileError {}

/// Generates the Rust constructor expression used by build-time and parity tests.
#[doc(hidden)]
#[must_use]
pub fn generate_document_expression(document: &NormalizedDocument) -> String {
    emit_document(document)
}

#[derive(Debug)]
struct GeneratedOutput {
    path: PathBuf,
    source: String,
}

fn compile_in(
    configuration: &CompilerConfiguration,
    manifest_dir: &Path,
    out_dir: &Path,
    emit: &mut dyn FnMut(&str),
) -> Result<GeneratedOutput, CompileError> {
    emit("cargo:rerun-if-env-changed=CARGO_MANIFEST_DIR");
    if configuration.entries.is_empty() {
        return Err(CompileError::new("no .fvui entry files were configured"));
    }

    let mut modules = BTreeMap::new();
    let mut tracked_paths = BTreeSet::new();
    let mut generated = String::from("// @generated by fvision-build; do not edit.\n\n");

    for entry in &configuration.entries {
        let (logical_name, absolute_path) = resolve_entry(manifest_dir, &entry.path)?;
        tracked_paths.insert(absolute_path.clone());
        emit_tracking(emit, &tracked_paths);

        let source = fs::read_to_string(&absolute_path).map_err(|error| {
            CompileError::new(format!(
                "{}: error[io]: cannot read .fvui entry: {error}",
                absolute_path.display()
            ))
        })?;
        let resolver = FileSourceResolver::new(manifest_dir);
        let frontend = compile_frontend(&logical_name, source, &resolver);
        collect_tracking_paths(manifest_dir, &frontend, &mut tracked_paths);
        emit_tracking(emit, &tracked_paths);

        let analysis = analyze(&frontend, &configuration.controls);
        let Some(document) = analysis.document else {
            return Err(CompileError::new(format_diagnostics(
                manifest_dir,
                &frontend.sources,
                &analysis.diagnostics,
            )));
        };

        let module = entry.module_name.as_ref().map_or_else(
            || module_name_for_path(&entry.path),
            |name| validate_module_name(name).map(str::to_owned),
        )?;
        if let Some(previous) = modules.insert(module.clone(), logical_name.clone()) {
            return Err(CompileError::new(format!(
                "generated module `{module}` collides for entries `{}` and `{logical_name}`; provide distinct module overrides",
                previous
            )));
        }
        let entry_source = emit_entry_module(&module, &document).map_err(CompileError::new)?;
        generated.push_str(&entry_source);
        generated.push('\n');
    }

    let path = write_generated(out_dir, &generated)?;
    emit(&format!(
        "cargo:rustc-env={GENERATED_ENV}={}",
        path.display()
    ));
    Ok(GeneratedOutput {
        path,
        source: generated,
    })
}

fn required_directory(variable: &str) -> Result<PathBuf, CompileError> {
    env::var_os(variable).map(PathBuf::from).ok_or_else(|| {
        CompileError::new(format!("build environment variable `{variable}` is unset"))
    })
}

fn resolve_entry(manifest_dir: &Path, entry: &Path) -> Result<(String, PathBuf), CompileError> {
    let absolute = if entry.is_absolute() {
        entry.to_path_buf()
    } else {
        manifest_dir.join(entry)
    };
    let relative = absolute.strip_prefix(manifest_dir).map_err(|_| {
        CompileError::new(format!(
            "entry `{}` is outside CARGO_MANIFEST_DIR `{}`",
            absolute.display(),
            manifest_dir.display()
        ))
    })?;
    let logical = relative.to_str().ok_or_else(|| {
        CompileError::new(format!(
            "entry path `{}` is not valid UTF-8",
            relative.display()
        ))
    })?;
    Ok((logical.replace('\\', "/"), absolute))
}

fn collect_tracking_paths(
    manifest_dir: &Path,
    frontend: &FrontendOutput,
    paths: &mut BTreeSet<PathBuf>,
) {
    for source in frontend.sources.iter() {
        paths.insert(manifest_dir.join(source.name()));
    }
    for (source_id, document) in &frontend.documents {
        let Some(source) = frontend.sources.get(*source_id) else {
            continue;
        };
        for import in &document.imports {
            if let Some(path) = safe_import_path(manifest_dir, source.name(), &import.path) {
                paths.insert(path);
            }
        }
    }
}

fn safe_import_path(manifest_dir: &Path, importing: &str, requested: &str) -> Option<PathBuf> {
    let requested = Path::new(requested);
    if requested.is_absolute()
        || requested
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return None;
    }
    let base = Path::new(importing)
        .parent()
        .unwrap_or_else(|| Path::new(""));
    Some(manifest_dir.join(base.join(requested)))
}

fn emit_tracking(emit: &mut dyn FnMut(&str), paths: &BTreeSet<PathBuf>) {
    for path in paths {
        emit(&format!("cargo:rerun-if-changed={}", path.display()));
    }
}

fn format_diagnostics(
    manifest_dir: &Path,
    sources: &SourceTable,
    diagnostics: &[Diagnostic],
) -> String {
    let mut output = String::new();
    for diagnostic in diagnostics {
        if !output.is_empty() {
            output.push('\n');
        }
        output.push_str(&format_diagnostic_line(
            manifest_dir,
            sources,
            diagnostic.primary,
            match diagnostic.severity {
                DiagnosticSeverity::Error => "error",
                DiagnosticSeverity::Warning => "warning",
            },
            diagnostic.category.as_str(),
            &diagnostic.message,
        ));
        for related in &diagnostic.related {
            output.push('\n');
            output.push_str("  = ");
            output.push_str(&format_diagnostic_line(
                manifest_dir,
                sources,
                related.span,
                "related",
                diagnostic.category.as_str(),
                &related.message,
            ));
        }
    }
    output
}

fn format_diagnostic_line(
    manifest_dir: &Path,
    sources: &SourceTable,
    span: fvision::declarative::fvui::Span,
    severity: &str,
    category: &str,
    message: &str,
) -> String {
    let Some(source) = sources.get(span.source()) else {
        return format!("<unknown>: {severity}[{category}]: {message}");
    };
    let location = source.location(span.start());
    let path = manifest_dir.join(source.name());
    format!(
        "{}:{}:{}: {severity}[{category}]: {message}",
        path.display(),
        location.line,
        location.column
    )
}

fn module_name_for_path(path: &Path) -> Result<String, CompileError> {
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| {
            CompileError::new(format!(
                "entry `{}` has no UTF-8 file stem for a generated module name",
                path.display()
            ))
        })?;
    let mut output = String::new();
    let mut previous_was_separator = false;
    for character in stem.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            if character.is_ascii_uppercase() {
                if !output.is_empty() && !previous_was_separator {
                    output.push('_');
                }
                output.push(character.to_ascii_lowercase());
            } else {
                output.push(character);
            }
            previous_was_separator = character == '_';
        } else if !output.is_empty() && !previous_was_separator {
            output.push('_');
            previous_was_separator = true;
        }
    }
    while output.ends_with('_') {
        output.pop();
    }
    if output.is_empty() {
        output.push_str("fvui");
    }
    if output.starts_with(|character: char| character.is_ascii_digit()) {
        output.insert(0, '_');
    }
    if is_rust_keyword(&output) {
        output.push_str("_fvui");
    }
    Ok(output)
}

fn validate_module_name(name: &str) -> Result<&str, CompileError> {
    let mut characters = name.chars();
    let valid_start = characters
        .next()
        .is_some_and(|value| value == '_' || value.is_ascii_alphabetic());
    if !valid_start
        || !characters.all(|value| value == '_' || value.is_ascii_alphanumeric())
        || is_rust_keyword(name)
    {
        return Err(CompileError::new(format!(
            "generated module override `{name}` is not a portable Rust identifier"
        )));
    }
    Ok(name)
}

fn is_rust_keyword(value: &str) -> bool {
    matches!(
        value,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "try"
    )
}

fn write_generated(out_dir: &Path, source: &str) -> Result<PathBuf, CompileError> {
    fs::create_dir_all(out_dir).map_err(|error| {
        CompileError::new(format!(
            "cannot create Cargo output directory `{}`: {error}",
            out_dir.display()
        ))
    })?;
    let hash = fnv1a(source.as_bytes());
    let final_path = out_dir.join(format!("{GENERATED_FILE_STEM}_{hash:016x}.rs"));
    if final_path.exists() {
        let existing = fs::read_to_string(&final_path).map_err(|error| {
            CompileError::new(format!(
                "cannot verify generated file `{}`: {error}",
                final_path.display()
            ))
        })?;
        if existing == source {
            return Ok(final_path);
        }
        return Err(CompileError::new(format!(
            "generated content hash collision at `{}`",
            final_path.display()
        )));
    }

    let temporary = out_dir.join(format!(
        ".{GENERATED_FILE_STEM}_{hash:016x}_{}.tmp",
        std::process::id()
    ));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)
        .map_err(|error| {
            CompileError::new(format!(
                "cannot create temporary generated file `{}`: {error}",
                temporary.display()
            ))
        })?;
    if let Err(error) = file
        .write_all(source.as_bytes())
        .and_then(|()| file.sync_all())
    {
        let _ = fs::remove_file(&temporary);
        return Err(CompileError::new(format!(
            "cannot write temporary generated file `{}`: {error}",
            temporary.display()
        )));
    }
    fs::rename(&temporary, &final_path).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        CompileError::new(format!(
            "cannot publish generated file `{}`: {error}",
            final_path.display()
        ))
    })?;
    Ok(final_path)
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn temporary_directory(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock is after Unix epoch")
            .as_nanos();
        let path = env::temp_dir().join(format!("fvision-build-{label}-{unique}"));
        fs::create_dir_all(&path).expect("temporary directory is created");
        path
    }

    fn generated_files(path: &Path) -> Vec<PathBuf> {
        if !path.exists() {
            return Vec::new();
        }
        let mut files = fs::read_dir(path)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
            .collect::<Vec<_>>();
        files.sort();
        files
    }

    #[test]
    fn module_names_are_deterministic_and_validated() {
        assert_eq!(
            module_name_for_path(Path::new("ui/MainWindow.fvui")).unwrap(),
            "main_window"
        );
        assert_eq!(
            module_name_for_path(Path::new("ui/123 test.fvui")).unwrap(),
            "_123_test"
        );
        assert_eq!(
            module_name_for_path(Path::new("ui/type.fvui")).unwrap(),
            "type_fvui"
        );
        assert_eq!(
            module_name_for_path(Path::new("ui/😀.fvui")).unwrap(),
            "fvui"
        );
        assert!(validate_module_name("valid_name").is_ok());
        assert!(validate_module_name("not-valid").is_err());
        assert!(validate_module_name("type").is_err());
    }

    #[test]
    fn compiles_multiple_entries_and_tracks_imports_deterministically() {
        let root = temporary_directory("entries");
        let out = root.join("out");
        fs::create_dir_all(root.join("ui")).unwrap();
        fs::write(
            root.join("ui/shared.fvui"),
            "fvui 1; component Shared { Text value { text: \"shared\"; } }",
        )
        .unwrap();
        fs::write(
            root.join("ui/main.fvui"),
            "fvui 1; import { Shared } from \"shared.fvui\"; ui { Shared shared {} }",
        )
        .unwrap();
        fs::write(
            root.join("ui/other.fvui"),
            "fvui 1; ui { Text value { text: \"other\"; } }",
        )
        .unwrap();

        let mut configuration = CompilerConfiguration::new();
        configuration.entry("ui/main.fvui").entry("ui/other.fvui");
        let mut directives = Vec::new();
        let output = compile_in(&configuration, &root, &out, &mut |line| {
            directives.push(line.to_owned());
        })
        .unwrap();

        assert!(output.path.exists());
        assert!(output.source.contains("pub mod main"));
        assert!(output.source.contains("pub mod other"));
        assert!(!output.source.contains("fvui 1;"));
        assert!(
            directives
                .iter()
                .any(|line| line.ends_with("ui/shared.fvui"))
        );
        assert!(
            directives
                .iter()
                .any(|line| line.starts_with("cargo:rustc-env="))
        );

        let mut second_directives = Vec::new();
        let second = compile_in(&configuration, &root, &out, &mut |line| {
            second_directives.push(line.to_owned());
        })
        .unwrap();
        assert_eq!(output.path, second.path);
        assert_eq!(output.source, second.source);
        assert_eq!(directives, second_directives);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn errors_report_locations_and_track_missing_imports_without_publishing() {
        let root = temporary_directory("errors");
        let out = root.join("out");
        fs::create_dir_all(root.join("ui")).unwrap();
        fs::write(
            root.join("ui/main.fvui"),
            "fvui 1; import { Missing } from \"missing.fvui\"; ui {}",
        )
        .unwrap();
        let mut configuration = CompilerConfiguration::new();
        configuration.entry("ui/main.fvui");
        let mut directives = Vec::new();
        let error = compile_in(&configuration, &root, &out, &mut |line| {
            directives.push(line.to_owned());
        })
        .unwrap_err();
        let message = error.to_string();
        assert!(message.contains("main.fvui:1:"));
        assert!(message.contains("error[missing-import]"));
        assert!(
            directives
                .iter()
                .any(|line| line.ends_with("ui/missing.fvui"))
        );
        assert!(!out.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn excessive_fvui_depth_reports_portable_error_without_publishing() {
        let root = temporary_directory("depth-limit");
        let out = root.join("out");
        let depth = fvision::declarative::fvui::MAX_CONTROL_DEPTH + 1;
        let mut source = String::from("fvui 1; ui {");
        for index in 0..depth - 1 {
            source.push_str(&format!(" Column c{index} {{"));
        }
        source.push_str(" Text leaf { text: \"ok\"; }");
        for _ in 0..depth - 1 {
            source.push_str(" }");
        }
        source.push_str(" }");
        fs::write(root.join("deep.fvui"), source).unwrap();

        let mut configuration = CompilerConfiguration::new();
        configuration.entry("deep.fvui");
        let error = compile_in(&configuration, &root, &out, &mut |_| {}).unwrap_err();
        assert!(error.to_string().contains("error[control-depth-limit]"));
        assert!(generated_files(&out).is_empty());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_module_collisions_and_invalid_overrides() {
        let root = temporary_directory("modules");
        let out = root.join("out");
        fs::write(root.join("same-name.fvui"), "fvui 1; ui {}").unwrap();
        fs::write(root.join("same_name.fvui"), "fvui 1; ui {}").unwrap();
        let mut collision = CompilerConfiguration::new();
        collision.entry("same-name.fvui").entry("same_name.fvui");
        let error = compile_in(&collision, &root, &out, &mut |_| {}).unwrap_err();
        assert!(error.to_string().contains("collides"));

        let mut invalid = CompilerConfiguration::new();
        invalid.named_entry("same-name.fvui", "type");
        let error = compile_in(&invalid, &root, &out, &mut |_| {}).unwrap_err();
        assert!(error.to_string().contains("not a portable Rust identifier"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_source_and_missing_custom_schema_never_publish_output() {
        let root = temporary_directory("validation");
        let out = root.join("out");
        fs::write(root.join("invalid.fvui"), "fvui 1; ui { Text broken {").unwrap();
        let mut invalid = CompilerConfiguration::new();
        invalid.entry("invalid.fvui");
        let error = compile_in(&invalid, &root, &out, &mut |_| {}).unwrap_err();
        assert!(error.to_string().contains("invalid.fvui:1:"));
        assert!(generated_files(&out).is_empty());

        fs::write(
            root.join("custom.fvui"),
            "fvui 1; ui { fixture.Badge badge {} }",
        )
        .unwrap();
        let mut custom = CompilerConfiguration::new();
        custom.entry("custom.fvui");
        let error = compile_in(&custom, &root, &out, &mut |_| {}).unwrap_err();
        assert!(
            error.to_string().contains("missing-custom-control"),
            "unexpected diagnostic: {error}"
        );
        assert!(generated_files(&out).is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn generated_binding_name_collisions_never_publish_partial_output() {
        let root = temporary_directory("binding-collision");
        let out = root.join("out");
        fs::write(
            root.join("collision.fvui"),
            r#"fvui 1;
               component Collision {
                   in property<int> itemCount = 1;
                   in property<int> item_count = 2;
                   Dialog shell { title: "collision"; Column body {} }
               }
               ui { Collision root {} }"#,
        )
        .unwrap();
        let mut configuration = CompilerConfiguration::new();
        configuration.entry("collision.fvui");
        let error = compile_in(&configuration, &root, &out, &mut |_| {}).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("generated property accessor name"));
        assert!(message.contains("itemCount"));
        assert!(message.contains("item_count"));
        assert!(generated_files(&out).is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_rebuild_cannot_publish_or_select_stale_output() {
        let root = temporary_directory("stale");
        let out = root.join("out");
        let entry = root.join("main.fvui");
        fs::write(&entry, "fvui 1; ui { Text value { text: \"valid\"; } }").unwrap();
        let mut configuration = CompilerConfiguration::new();
        configuration.entry("main.fvui");
        let first = compile_in(&configuration, &root, &out, &mut |_| {}).unwrap();
        let first_source = fs::read_to_string(&first.path).unwrap();

        fs::write(&entry, "fvui 1; ui { Text value {").unwrap();
        let mut directives = Vec::new();
        assert!(
            compile_in(&configuration, &root, &out, &mut |line| {
                directives.push(line.to_owned());
            })
            .is_err()
        );
        assert_eq!(generated_files(&out), vec![first.path.clone()]);
        assert_eq!(fs::read_to_string(first.path).unwrap(), first_source);
        assert!(
            directives
                .iter()
                .all(|line| !line.starts_with("cargo:rustc-env="))
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tracking_and_output_follow_entry_import_and_created_missing_file_changes() {
        let root = temporary_directory("tracking");
        let out = root.join("out");
        fs::create_dir_all(root.join("ui")).unwrap();
        let entry = root.join("ui/main.fvui");
        let imported = root.join("ui/shared.fvui");
        fs::write(
            &imported,
            "fvui 1; component Shared { Text value { text: \"one\"; } }",
        )
        .unwrap();
        fs::write(
            &entry,
            "fvui 1; import { Shared } from \"shared.fvui\"; ui { Shared shared {} }",
        )
        .unwrap();
        let mut configuration = CompilerConfiguration::new();
        configuration.entry("ui/main.fvui");
        let mut directives = Vec::new();
        let first = compile_in(&configuration, &root, &out, &mut |line| {
            directives.push(line.to_owned());
        })
        .unwrap();
        assert!(directives.iter().any(|line| line.ends_with("ui/main.fvui")));
        assert!(
            directives
                .iter()
                .any(|line| line.ends_with("ui/shared.fvui"))
        );

        fs::write(
            &imported,
            "fvui 1; component Shared { Text value { text: \"two\"; } }",
        )
        .unwrap();
        let second = compile_in(&configuration, &root, &out, &mut |_| {}).unwrap();
        assert_ne!(first.path, second.path);

        fs::write(
            &entry,
            "fvui 1; import { Shared } from \"shared.fvui\"; ui { Shared shared {} Text extra { text: \"entry changed\"; } }",
        )
        .unwrap();
        let third = compile_in(&configuration, &root, &out, &mut |_| {}).unwrap();
        assert_ne!(second.path, third.path);

        fs::write(
            &entry,
            "fvui 1; import { Later } from \"later.fvui\"; ui { Later later {} }",
        )
        .unwrap();
        let mut missing_directives = Vec::new();
        assert!(
            compile_in(&configuration, &root, &out, &mut |line| {
                missing_directives.push(line.to_owned());
            })
            .is_err()
        );
        assert!(
            missing_directives
                .iter()
                .any(|line| line.ends_with("ui/later.fvui"))
        );
        fs::write(
            root.join("ui/later.fvui"),
            "fvui 1; component Later { Text value { text: \"created\"; } }",
        )
        .unwrap();
        let created = compile_in(&configuration, &root, &out, &mut |_| {}).unwrap();
        assert!(created.path.exists());
        assert_ne!(third.path, created.path);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn package_metadata_matches_the_runtime_crate_release_policy() {
        assert_eq!(env!("CARGO_PKG_LICENSE"), "GPL-3.0-only");
        assert_eq!(env!("CARGO_PKG_RUST_VERSION"), "1.96");
        assert_eq!(
            env!("CARGO_PKG_AUTHORS"),
            "AMEBA Technologies GmbH & Co. KG"
        );
    }
}
