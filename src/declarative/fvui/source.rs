use std::collections::BTreeMap;

use super::{SourceId, SourceLocation, Span};

/// One named UTF-8 source and its line index.
#[derive(Debug, Clone)]
pub struct SourceFile {
    id: SourceId,
    name: String,
    text: String,
    line_starts: Vec<usize>,
}

impl SourceFile {
    fn new(id: SourceId, name: String, text: String) -> Self {
        let mut line_starts = vec![0];
        line_starts.extend(
            text.char_indices()
                .filter_map(|(offset, ch)| (ch == '\n').then_some(offset + 1)),
        );
        Self {
            id,
            name,
            text,
            line_starts,
        }
    }

    #[must_use]
    pub const fn id(&self) -> SourceId {
        self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn location(&self, byte_offset: usize) -> SourceLocation {
        let offset = byte_offset.min(self.text.len());
        let line_index = self.line_starts.partition_point(|start| *start <= offset) - 1;
        let line_start = self.line_starts[line_index];
        let column = self.text[line_start..offset].chars().count() + 1;
        SourceLocation {
            line: line_index + 1,
            column,
        }
    }

    #[must_use]
    pub fn span_locations(&self, span: Span) -> (SourceLocation, SourceLocation) {
        debug_assert_eq!(span.source(), self.id);
        (self.location(span.start()), self.location(span.end()))
    }
}

/// Sources participating in one portable compilation.
#[derive(Debug, Clone, Default)]
pub struct SourceTable {
    files: Vec<SourceFile>,
    by_name: BTreeMap<String, SourceId>,
}

impl SourceTable {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            files: Vec::new(),
            by_name: BTreeMap::new(),
        }
    }

    /// Adds a source, returning the existing identity when its name is already present.
    pub fn add(&mut self, name: impl Into<String>, text: impl Into<String>) -> SourceId {
        let name = name.into();
        if let Some(id) = self.by_name.get(&name) {
            return *id;
        }
        let id = SourceId::from_index(self.files.len());
        self.files
            .push(SourceFile::new(id, name.clone(), text.into()));
        self.by_name.insert(name, id);
        id
    }

    pub(super) fn add_unique(&mut self, name: String, text: String) -> Result<SourceId, SourceId> {
        if let Some(id) = self.by_name.get(&name) {
            return Err(*id);
        }
        let id = SourceId::from_index(self.files.len());
        self.files.push(SourceFile::new(id, name.clone(), text));
        self.by_name.insert(name, id);
        Ok(id)
    }

    #[must_use]
    pub fn get(&self, id: SourceId) -> Option<&SourceFile> {
        self.files.get(id.index())
    }

    #[must_use]
    pub fn find(&self, name: &str) -> Option<SourceId> {
        self.by_name.get(name).copied()
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.files.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &SourceFile> {
        self.files.iter()
    }
}
