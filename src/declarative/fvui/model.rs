use super::{ModelId, PortableType, UiValue};

/// One typed observable-model row with an optional stable identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRow {
    pub key: Option<String>,
    pub value: UiValue,
}

impl ModelRow {
    #[must_use]
    pub fn new(value: UiValue) -> Self {
        Self { key: None, value }
    }

    #[must_use]
    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
}

/// One hierarchical row used by tree-backed controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeModelRow {
    pub row: ModelRow,
    pub expanded: bool,
    pub children: Vec<TreeModelRow>,
}

/// One portable observable-model notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChange {
    pub revision: u64,
    pub kind: ModelChangeKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelChangeKind {
    Reset,
    Insert {
        index: usize,
    },
    Remove {
        index: usize,
    },
    Replace {
        index: usize,
    },
    Move {
        from: usize,
        to: usize,
    },
    Field {
        index: usize,
        field: usize,
    },
    TreeReset,
    TreeInsert {
        parent: Vec<usize>,
        index: usize,
    },
    TreeRemove {
        parent: Vec<usize>,
        index: usize,
    },
    TreeReplace {
        path: Vec<usize>,
    },
    TreeMove {
        parent: Vec<usize>,
        from: usize,
        to: usize,
    },
    TreeField {
        path: Vec<usize>,
        field: usize,
    },
}

/// Cursor used to consume model notifications without callbacks or runtime
/// language objects in the portable model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSubscription {
    next_revision: u64,
}

impl TreeModelRow {
    #[must_use]
    pub fn new(value: UiValue) -> Self {
        Self {
            row: ModelRow::new(value),
            expanded: true,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_children(mut self, children: impl IntoIterator<Item = TreeModelRow>) -> Self {
        self.children.extend(children);
        self
    }

    #[must_use]
    pub fn with_child(mut self, child: TreeModelRow) -> Self {
        self.children.push(child);
        self
    }

    #[must_use]
    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.row.key = Some(key.into());
        self
    }

    #[must_use]
    pub const fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }
}

/// Retained typed model payload. Mutations are applied through `MountedFvui`
/// so affected collection controls can be refreshed in the same transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObservableModel {
    List {
        item_type: PortableType,
        rows: Vec<ModelRow>,
        revision: u64,
        changes: Vec<ModelChange>,
    },
    Tree {
        item_type: PortableType,
        roots: Vec<TreeModelRow>,
        revision: u64,
        changes: Vec<ModelChange>,
    },
}

impl ObservableModel {
    #[must_use]
    pub fn list(item_type: PortableType, rows: impl IntoIterator<Item = ModelRow>) -> Self {
        Self::List {
            item_type,
            rows: rows.into_iter().collect(),
            revision: 0,
            changes: Vec::new(),
        }
    }

    #[must_use]
    pub fn tree(item_type: PortableType, roots: impl IntoIterator<Item = TreeModelRow>) -> Self {
        Self::Tree {
            item_type,
            roots: roots.into_iter().collect(),
            revision: 0,
            changes: Vec::new(),
        }
    }

    #[must_use]
    pub const fn item_type(&self) -> &PortableType {
        match self {
            Self::List { item_type, .. } | Self::Tree { item_type, .. } => item_type,
        }
    }

    #[must_use]
    pub const fn revision(&self) -> u64 {
        match self {
            Self::List { revision, .. } | Self::Tree { revision, .. } => *revision,
        }
    }

    #[must_use]
    pub const fn subscribe(&self) -> ModelSubscription {
        ModelSubscription {
            next_revision: self.revision().wrapping_add(1),
        }
    }

    pub fn changes_since(&self, subscription: &mut ModelSubscription) -> Vec<ModelChange> {
        let changes = match self {
            Self::List { changes, .. } | Self::Tree { changes, .. } => changes,
        };
        let result = changes
            .iter()
            .filter(|change| change.revision >= subscription.next_revision)
            .cloned()
            .collect();
        subscription.next_revision = self.revision().wrapping_add(1);
        result
    }

    pub fn reset(&mut self, rows: Vec<ModelRow>) -> Result<(), ModelError> {
        let Self::List {
            item_type,
            rows: current,
            revision,
            changes,
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        validate_rows(item_type, &rows)?;
        ensure_unique_keys(&rows)?;
        *current = rows;
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::Reset,
        });
        Ok(())
    }

    pub fn reset_tree(&mut self, roots: Vec<TreeModelRow>) -> Result<(), ModelError> {
        let Self::Tree {
            item_type,
            roots: current,
            revision,
            changes,
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        validate_tree_rows(item_type, &roots)?;
        ensure_unique_tree_keys(&roots)?;
        *current = roots;
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::TreeReset,
        });
        Ok(())
    }

    pub fn insert_tree(
        &mut self,
        parent: &[usize],
        index: usize,
        row: TreeModelRow,
    ) -> Result<(), ModelError> {
        let Self::Tree {
            item_type,
            roots,
            revision,
            changes,
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        validate_tree_rows(item_type, std::slice::from_ref(&row))?;
        ensure_unique_tree_keys(std::slice::from_ref(&row))?;
        let existing_keys = tree_keys(roots);
        for key in tree_keys(std::slice::from_ref(&row)) {
            if existing_keys.contains(&key) {
                return Err(ModelError::DuplicateKey(key));
            }
        }
        let children = tree_children_mut(roots, parent)?;
        if index > children.len() {
            return Err(ModelError::IndexOutOfRange);
        }
        children.insert(index, row);
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::TreeInsert {
                parent: parent.to_vec(),
                index,
            },
        });
        Ok(())
    }

    pub fn remove_tree(
        &mut self,
        parent: &[usize],
        index: usize,
    ) -> Result<TreeModelRow, ModelError> {
        let Self::Tree {
            roots,
            revision,
            changes,
            ..
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        let children = tree_children_mut(roots, parent)?;
        if index >= children.len() {
            return Err(ModelError::IndexOutOfRange);
        }
        let removed = children.remove(index);
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::TreeRemove {
                parent: parent.to_vec(),
                index,
            },
        });
        Ok(removed)
    }

    pub fn replace_tree(
        &mut self,
        path: &[usize],
        row: TreeModelRow,
    ) -> Result<TreeModelRow, ModelError> {
        let Self::Tree {
            item_type,
            roots,
            revision,
            changes,
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        validate_tree_rows(item_type, std::slice::from_ref(&row))?;
        ensure_unique_tree_keys(std::slice::from_ref(&row))?;
        let (&index, parent) = path.split_last().ok_or(ModelError::IndexOutOfRange)?;
        let replacement_keys = tree_keys(std::slice::from_ref(&row));
        let previous = {
            let children = tree_children_mut(roots, parent)?;
            children
                .get(index)
                .ok_or(ModelError::IndexOutOfRange)?
                .clone()
        };
        let previous_keys = tree_keys(std::slice::from_ref(&previous));
        for key in replacement_keys {
            if !previous_keys.contains(&key) && tree_keys(roots).contains(&key) {
                return Err(ModelError::DuplicateKey(key));
            }
        }
        let children = tree_children_mut(roots, parent)?;
        let previous = std::mem::replace(&mut children[index], row);
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::TreeReplace {
                path: path.to_vec(),
            },
        });
        Ok(previous)
    }

    pub fn move_tree(
        &mut self,
        parent: &[usize],
        from: usize,
        to: usize,
    ) -> Result<(), ModelError> {
        let Self::Tree {
            roots,
            revision,
            changes,
            ..
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        let children = tree_children_mut(roots, parent)?;
        if from >= children.len() || to >= children.len() {
            return Err(ModelError::IndexOutOfRange);
        }
        if from != to {
            let row = children.remove(from);
            children.insert(to, row);
            *revision = revision.wrapping_add(1);
            changes.push(ModelChange {
                revision: *revision,
                kind: ModelChangeKind::TreeMove {
                    parent: parent.to_vec(),
                    from,
                    to,
                },
            });
        }
        Ok(())
    }

    pub fn replace_tree_record_field(
        &mut self,
        path: &[usize],
        field: usize,
        value: UiValue,
    ) -> Result<UiValue, ModelError> {
        let Self::Tree {
            roots,
            revision,
            changes,
            ..
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        let row = tree_row_mut(roots, path)?;
        let UiValue::Record { fields, .. } = &mut row.row.value else {
            return Err(ModelError::TypeMismatch);
        };
        if field >= fields.len() {
            return Err(ModelError::IndexOutOfRange);
        }
        let previous = std::mem::replace(&mut fields[field], value);
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::TreeField {
                path: path.to_vec(),
                field,
            },
        });
        Ok(previous)
    }

    pub fn insert(&mut self, index: usize, row: ModelRow) -> Result<(), ModelError> {
        let Self::List {
            item_type,
            rows,
            revision,
            changes,
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        validate_value(item_type, &row.value)?;
        if index > rows.len() {
            return Err(ModelError::IndexOutOfRange);
        }
        if row.key.as_ref().is_some_and(|key| {
            rows.iter()
                .any(|existing| existing.key.as_ref() == Some(key))
        }) {
            return Err(ModelError::DuplicateKey(row.key.unwrap()));
        }
        rows.insert(index, row);
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::Insert { index },
        });
        Ok(())
    }

    pub fn remove(&mut self, index: usize) -> Result<ModelRow, ModelError> {
        let Self::List {
            rows,
            revision,
            changes,
            ..
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        if index >= rows.len() {
            return Err(ModelError::IndexOutOfRange);
        }
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::Remove { index },
        });
        Ok(rows.remove(index))
    }

    pub fn replace(&mut self, index: usize, row: ModelRow) -> Result<ModelRow, ModelError> {
        let Self::List {
            item_type,
            rows,
            revision,
            changes,
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        validate_value(item_type, &row.value)?;
        if index >= rows.len() {
            return Err(ModelError::IndexOutOfRange);
        }
        if row.key.as_ref().is_some_and(|key| {
            rows.iter().enumerate().any(|(candidate, existing)| {
                candidate != index && existing.key.as_ref() == Some(key)
            })
        }) {
            return Err(ModelError::DuplicateKey(row.key.unwrap()));
        }
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::Replace { index },
        });
        Ok(std::mem::replace(&mut rows[index], row))
    }

    pub fn move_row(&mut self, from: usize, to: usize) -> Result<(), ModelError> {
        let Self::List {
            rows,
            revision,
            changes,
            ..
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        if from >= rows.len() || to >= rows.len() {
            return Err(ModelError::IndexOutOfRange);
        }
        if from != to {
            let row = rows.remove(from);
            rows.insert(to, row);
            *revision = revision.wrapping_add(1);
            changes.push(ModelChange {
                revision: *revision,
                kind: ModelChangeKind::Move { from, to },
            });
        }
        Ok(())
    }

    pub fn replace_record_field(
        &mut self,
        index: usize,
        field: usize,
        value: UiValue,
    ) -> Result<UiValue, ModelError> {
        let Self::List {
            rows,
            revision,
            changes,
            ..
        } = self
        else {
            return Err(ModelError::WrongKind);
        };
        let Some(ModelRow {
            value: UiValue::Record { fields, .. },
            ..
        }) = rows.get_mut(index)
        else {
            return Err(ModelError::IndexOutOfRange);
        };
        if field >= fields.len() {
            return Err(ModelError::IndexOutOfRange);
        }
        let previous = std::mem::replace(&mut fields[field], value);
        *revision = revision.wrapping_add(1);
        changes.push(ModelChange {
            revision: *revision,
            kind: ModelChangeKind::Field { index, field },
        });
        Ok(previous)
    }

    #[must_use]
    pub fn rows(&self) -> Option<&[ModelRow]> {
        match self {
            Self::List { rows, .. } => Some(rows),
            Self::Tree { .. } => None,
        }
    }

    #[must_use]
    pub fn roots(&self) -> Option<&[TreeModelRow]> {
        match self {
            Self::Tree { roots, .. } => Some(roots),
            Self::List { .. } => None,
        }
    }
}

#[cfg(test)]
mod locality_tests {
    use super::*;

    #[test]
    fn large_model_mutation_emits_one_row_local_notification() {
        let rows = (0..4096)
            .map(|index| ModelRow::new(UiValue::Int(index)).with_key(index.to_string()))
            .collect::<Vec<_>>();
        let mut model = ObservableModel::list(PortableType::Int, rows);
        let mut subscription = model.subscribe();

        let previous = model
            .replace(2048, ModelRow::new(UiValue::Int(9_999)).with_key("2048"))
            .expect("one row is replaceable");
        let changes = model.changes_since(&mut subscription);

        assert_eq!(previous.value, UiValue::Int(2048));
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind, ModelChangeKind::Replace { index: 2048 });
        assert_eq!(model.revision(), 1);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    Unknown(ModelId),
    WrongKind,
    TypeMismatch,
    IndexOutOfRange,
    DuplicateKey(String),
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for ModelError {}

fn validate_rows(item_type: &PortableType, rows: &[ModelRow]) -> Result<(), ModelError> {
    for row in rows {
        validate_value(item_type, &row.value)?;
    }
    Ok(())
}

fn validate_tree_rows(item_type: &PortableType, rows: &[TreeModelRow]) -> Result<(), ModelError> {
    for row in rows {
        validate_value(item_type, &row.row.value)?;
        validate_tree_rows(item_type, &row.children)?;
    }
    Ok(())
}

fn tree_children_mut<'a>(
    roots: &'a mut Vec<TreeModelRow>,
    parent: &[usize],
) -> Result<&'a mut Vec<TreeModelRow>, ModelError> {
    let mut children = roots;
    for index in parent {
        children = &mut children
            .get_mut(*index)
            .ok_or(ModelError::IndexOutOfRange)?
            .children;
    }
    Ok(children)
}

fn tree_row_mut<'a>(
    roots: &'a mut Vec<TreeModelRow>,
    path: &[usize],
) -> Result<&'a mut TreeModelRow, ModelError> {
    let (&index, parent) = path.split_last().ok_or(ModelError::IndexOutOfRange)?;
    tree_children_mut(roots, parent)?
        .get_mut(index)
        .ok_or(ModelError::IndexOutOfRange)
}

fn tree_keys(rows: &[TreeModelRow]) -> std::collections::BTreeSet<String> {
    fn collect(rows: &[TreeModelRow], keys: &mut std::collections::BTreeSet<String>) {
        for row in rows {
            if let Some(key) = &row.row.key {
                keys.insert(key.clone());
            }
            collect(&row.children, keys);
        }
    }
    let mut keys = std::collections::BTreeSet::new();
    collect(rows, &mut keys);
    keys
}

fn ensure_unique_tree_keys(rows: &[TreeModelRow]) -> Result<(), ModelError> {
    fn collect(
        rows: &[TreeModelRow],
        keys: &mut std::collections::BTreeSet<String>,
    ) -> Result<(), ModelError> {
        for row in rows {
            if let Some(key) = &row.row.key
                && !keys.insert(key.clone())
            {
                return Err(ModelError::DuplicateKey(key.clone()));
            }
            collect(&row.children, keys)?;
        }
        Ok(())
    }
    collect(rows, &mut std::collections::BTreeSet::new())
}

fn ensure_unique_keys(rows: &[ModelRow]) -> Result<(), ModelError> {
    let mut keys = std::collections::BTreeSet::new();
    for key in rows.iter().filter_map(|row| row.key.as_ref()) {
        if !keys.insert(key) {
            return Err(ModelError::DuplicateKey(key.clone()));
        }
    }
    Ok(())
}

fn validate_value(item_type: &PortableType, value: &UiValue) -> Result<(), ModelError> {
    let valid = match (item_type, value) {
        (PortableType::Bool, UiValue::Bool(_))
        | (PortableType::Int, UiValue::Int(_))
        | (PortableType::String, UiValue::String(_))
        | (PortableType::Model(_), UiValue::Model(_)) => true,
        (PortableType::Enum(left), UiValue::Enum { ty: right, .. })
        | (PortableType::Record(left), UiValue::Record { ty: right, .. }) => left == right,
        (PortableType::Optional(_), UiValue::Optional(None)) => true,
        (PortableType::Optional(inner), UiValue::Optional(Some(value))) => {
            validate_value(inner, value).is_ok()
        }
        _ => false,
    };
    valid.then_some(()).ok_or(ModelError::TypeMismatch)
}
