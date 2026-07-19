use std::collections::{BTreeMap, BTreeSet};

use super::{
    Diagnostic, Document, MAX_IMPORT_DEPTH, MAX_SOURCE_COUNT, SourceId, SourceResolver,
    SourceTable, parse,
};

/// Parsed multi-source frontend output before semantic normalization.
#[derive(Debug, Clone)]
pub struct FrontendOutput {
    pub sources: SourceTable,
    pub documents: BTreeMap<SourceId, Document>,
    pub root: SourceId,
    pub diagnostics: Vec<Diagnostic>,
}

impl FrontendOutput {
    #[must_use]
    pub fn has_errors(&self) -> bool {
        !self.diagnostics.is_empty()
    }
}

/// Parses a root source and all imports through the host-owned resolver.
#[must_use]
pub fn compile(
    source_name: impl Into<String>,
    source_text: impl Into<String>,
    resolver: &dyn SourceResolver,
) -> FrontendOutput {
    let mut compiler = Compiler {
        sources: SourceTable::new(),
        documents: BTreeMap::new(),
        diagnostics: Vec::new(),
        visiting: Vec::new(),
        complete: BTreeSet::new(),
        import_depth_reported: false,
        source_count_reported: false,
    };
    let root = compiler
        .sources
        .add_unique(source_name.into(), source_text.into())
        .expect("new source table accepts its root");
    compiler.visit(root, resolver);
    FrontendOutput {
        sources: compiler.sources,
        documents: compiler.documents,
        root,
        diagnostics: compiler.diagnostics,
    }
}

struct Compiler {
    sources: SourceTable,
    documents: BTreeMap<SourceId, Document>,
    diagnostics: Vec<Diagnostic>,
    visiting: Vec<SourceId>,
    complete: BTreeSet<SourceId>,
    import_depth_reported: bool,
    source_count_reported: bool,
}

impl Compiler {
    fn visit(&mut self, source_id: SourceId, resolver: &dyn SourceResolver) {
        if self.complete.contains(&source_id) {
            return;
        }
        self.visiting.push(source_id);
        let output = parse(
            self.sources
                .get(source_id)
                .expect("source identity is valid"),
        );
        self.diagnostics.extend(output.diagnostics);
        let Some(document) = output.document else {
            self.visiting.pop();
            self.complete.insert(source_id);
            return;
        };

        let importing_name = self.sources.get(source_id).unwrap().name().to_string();
        for import in &document.imports {
            let (logical_name, text) = match resolver.resolve(&importing_name, &import.path) {
                Ok(value) => value,
                Err(error) => {
                    self.diagnostics.push(Diagnostic::error(
                        "missing-import",
                        import.path_span,
                        format!("cannot resolve import `{}`: {error}", import.path),
                    ));
                    continue;
                }
            };
            let imported_id = if let Some(existing_id) = self.sources.find(&logical_name) {
                let existing = self.sources.get(existing_id).unwrap();
                if existing.text() != text {
                    self.diagnostics.push(
                        Diagnostic::error(
                            "duplicate-source",
                            import.path_span,
                            format!("source `{logical_name}` resolved to conflicting contents"),
                        )
                        .related(
                            super::Span::new(existing_id, 0, 0),
                            "the logical source name was loaded here first",
                        ),
                    );
                    continue;
                }
                existing_id
            } else {
                if self.visiting.len() >= MAX_IMPORT_DEPTH {
                    if !self.import_depth_reported {
                        self.diagnostics.push(Diagnostic::error(
                            "import-depth-limit",
                            import.path_span,
                            format!(
                                ".fvui import depth exceeds the limit of {MAX_IMPORT_DEPTH} sources"
                            ),
                        ));
                        self.import_depth_reported = true;
                    }
                    continue;
                }
                if self.sources.len() >= MAX_SOURCE_COUNT {
                    if !self.source_count_reported {
                        self.diagnostics.push(Diagnostic::error(
                            "source-count-limit",
                            import.path_span,
                            format!(
                                ".fvui compilation exceeds the limit of {MAX_SOURCE_COUNT} distinct sources"
                            ),
                        ));
                        self.source_count_reported = true;
                    }
                    continue;
                }
                self.sources
                    .add_unique(logical_name, text)
                    .expect("source name was checked above")
            };

            if let Some(position) = self.visiting.iter().position(|id| *id == imported_id) {
                let mut diagnostic = Diagnostic::error(
                    "import-cycle",
                    import.path_span,
                    "import creates a source cycle",
                );
                for cycle_id in &self.visiting[position..] {
                    diagnostic = diagnostic.related(
                        super::Span::new(*cycle_id, 0, 0),
                        format!(
                            "cycle includes `{}`",
                            self.sources.get(*cycle_id).unwrap().name()
                        ),
                    );
                }
                self.diagnostics.push(diagnostic);
                continue;
            }
            self.visit(imported_id, resolver);
        }
        self.documents.insert(source_id, document);
        self.visiting.pop();
        self.complete.insert(source_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::declarative::fvui::FileSourceResolver;
    use crate::declarative::fvui::MemorySourceResolver;
    use std::{cell::Cell, io};

    fn import_chain(source_count: usize) -> (String, MemorySourceResolver) {
        let mut resolver = MemorySourceResolver::new();
        let mut root = String::from("fvui 1;");
        for index in 0..source_count {
            let mut source = format!("fvui 1; component C{index} {{}}");
            if index + 1 < source_count {
                source.push_str(&format!(
                    " import {{ C{} }} from \"s{}.fvui\";",
                    index + 1,
                    index + 1
                ));
            }
            if index == 0 {
                root = format!("{source} ui {{}}");
            } else {
                resolver = resolver.source(format!("s{index}.fvui"), source);
            }
        }
        (root, resolver)
    }

    fn import_fanout(source_count: usize) -> (String, MemorySourceResolver) {
        let mut resolver = MemorySourceResolver::new();
        let mut root = String::from("fvui 1;");
        for index in 1..source_count {
            root.push_str(&format!(" import {{ C{index} }} from \"s{index}.fvui\";"));
            resolver = resolver.source(
                format!("s{index}.fvui"),
                format!("fvui 1; component C{index} {{}}"),
            );
        }
        root.push_str(" ui {}");
        (root, resolver)
    }

    #[test]
    fn resolves_relative_imports_and_detects_cycles() {
        let main = "fvui 1; import { Child } from \"child.fvui\"; ui {}";
        let resolver = MemorySourceResolver::new()
            .source(
                "views/child.fvui",
                "fvui 1; import { Root } from \"main.fvui\";",
            )
            .source("views/main.fvui", main);
        let output = compile("views/main.fvui", main, &resolver);
        assert_eq!(output.sources.iter().count(), 2);
        let cycle = output
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.category.as_str() == "import-cycle")
            .expect("cycle diagnostic is present");
        assert_eq!(cycle.related.len(), 2);
    }

    #[test]
    fn reports_missing_imports() {
        let output = compile(
            "main.fvui",
            "fvui 1; import { Missing } from \"missing.fvui\"; ui {}",
            &MemorySourceResolver::new(),
        );
        assert!(
            output
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.category.as_str() == "missing-import")
        );
    }

    struct ConflictingResolver {
        calls: Cell<usize>,
    }

    impl SourceResolver for ConflictingResolver {
        fn resolve(
            &self,
            _importing_source: &str,
            requested: &str,
        ) -> io::Result<(String, String)> {
            let call = self.calls.get();
            self.calls.set(call + 1);
            Ok((
                "shared.fvui".to_string(),
                format!("fvui 1; # {requested} {call}"),
            ))
        }
    }

    #[test]
    fn rejects_conflicting_duplicate_logical_sources() {
        let resolver = ConflictingResolver {
            calls: Cell::new(0),
        };
        let output = compile(
            "main.fvui",
            "fvui 1; import { A } from \"a.fvui\"; import { B } from \"b.fvui\"; ui {}",
            &resolver,
        );
        assert!(
            output
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.category.as_str() == "duplicate-source")
        );
    }

    #[cfg(unix)]
    #[test]
    fn filesystem_aliases_share_compiler_source_identity() {
        use std::{
            fs,
            os::unix::fs::symlink,
            time::{SystemTime, UNIX_EPOCH},
        };

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fvision-fvui-compiler-alias-{unique}"));
        fs::create_dir_all(root.join("components")).unwrap();
        let library = "fvui 1; component A: StaticText {} component B: StaticText {}";
        fs::write(root.join("components/shared.fvui"), library).unwrap();
        symlink(root.join("components/shared.fvui"), root.join("alias.fvui")).unwrap();

        let output = compile(
            "main.fvui",
            "fvui 1; import { A } from \"alias.fvui\"; import { B } from \"components/shared.fvui\"; ui {}",
            &FileSourceResolver::new(&root),
        );
        assert_eq!(output.sources.iter().count(), 2);
        assert!(output.sources.find("components/shared.fvui").is_some());
        assert!(output.sources.find("alias.fvui").is_none());
        assert!(
            !output
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.category.as_str() == "duplicate-source")
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn import_depth_accepts_the_limit_and_rejects_the_next_source() {
        for source_count in [MAX_IMPORT_DEPTH - 1, MAX_IMPORT_DEPTH] {
            let (root, resolver) = import_chain(source_count);
            let output = compile("s0.fvui", root, &resolver);
            assert!(
                !output
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.category.as_str() == "import-depth-limit"),
                "source count {source_count} should be accepted"
            );
            assert_eq!(output.sources.len(), source_count);
        }

        let (root, resolver) = import_chain(MAX_IMPORT_DEPTH + 1);
        let output = compile("s0.fvui", root, &resolver);
        assert_eq!(output.sources.len(), MAX_IMPORT_DEPTH);
        assert_eq!(
            output
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.category.as_str() == "import-depth-limit")
                .count(),
            1
        );
    }

    #[test]
    fn source_count_accepts_the_limit_and_reports_one_excess_diagnostic() {
        for source_count in [MAX_SOURCE_COUNT - 1, MAX_SOURCE_COUNT] {
            let (root, resolver) = import_fanout(source_count);
            let output = compile("s0.fvui", root, &resolver);
            assert!(
                !output
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.category.as_str() == "source-count-limit"),
                "source count {source_count} should be accepted"
            );
            assert_eq!(output.sources.len(), source_count);
        }

        let (root, resolver) = import_fanout(MAX_SOURCE_COUNT + 1);
        let output = compile("s0.fvui", root, &resolver);
        assert_eq!(output.sources.len(), MAX_SOURCE_COUNT);
        assert_eq!(
            output
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.category.as_str() == "source-count-limit")
                .count(),
            1
        );
    }
}
