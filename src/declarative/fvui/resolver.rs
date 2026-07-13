use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

/// Host-owned source lookup used by portable imports.
pub trait SourceResolver {
    fn resolve(&self, importing_source: &str, requested: &str) -> io::Result<(String, String)>;
}

/// In-memory resolver suitable for tests, embedded resources, and generated hosts.
#[derive(Debug, Clone, Default)]
pub struct MemorySourceResolver {
    sources: BTreeMap<String, String>,
}

impl MemorySourceResolver {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            sources: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn source(mut self, name: impl Into<String>, text: impl Into<String>) -> Self {
        self.sources.insert(name.into(), text.into());
        self
    }
}

impl SourceResolver for MemorySourceResolver {
    fn resolve(&self, importing_source: &str, requested: &str) -> io::Result<(String, String)> {
        let logical = logical_import_name(importing_source, requested)?;
        self.sources
            .get(&logical)
            .cloned()
            .map(|text| (logical.clone(), text))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, logical))
    }
}

fn logical_import_name(importing_source: &str, requested: &str) -> io::Result<String> {
    let requested = Path::new(requested);
    if requested.is_absolute()
        || requested
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "import escapes the logical source root",
        ));
    }
    let base = Path::new(importing_source)
        .parent()
        .unwrap_or_else(|| Path::new(""));
    Ok(base.join(requested).to_string_lossy().replace('\\', "/"))
}

/// Filesystem resolver rooted at one directory.
#[derive(Debug, Clone)]
pub struct FileSourceResolver {
    root: PathBuf,
}

impl FileSourceResolver {
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn checked_path(&self, importing_source: &str, requested: &str) -> io::Result<PathBuf> {
        let base = Path::new(importing_source)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        let relative = base.join(requested);
        if relative.is_absolute()
            || relative
                .components()
                .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "import escapes the resolver root",
            ));
        }
        Ok(self.root.join(relative))
    }
}

impl SourceResolver for FileSourceResolver {
    fn resolve(&self, importing_source: &str, requested: &str) -> io::Result<(String, String)> {
        let path = self.checked_path(importing_source, requested)?;
        let text = fs::read_to_string(&path)?;
        let logical = path
            .strip_prefix(&self.root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        Ok((logical, text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn filesystem_resolver_uses_importing_file_directory() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fvision-fvui-resolver-{unique}"));
        fs::create_dir_all(root.join("views")).unwrap();
        fs::write(root.join("views/child.fvui"), "fvui 1;").unwrap();

        let resolver = FileSourceResolver::new(&root);
        let (name, text) = resolver.resolve("views/main.fvui", "child.fvui").unwrap();
        assert_eq!(name, "views/child.fvui");
        assert_eq!(text, "fvui 1;");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolvers_reject_parent_traversal() {
        let memory = MemorySourceResolver::new();
        assert_eq!(
            memory
                .resolve("views/main.fvui", "../secret.fvui")
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        let files = FileSourceResolver::new(std::env::temp_dir());
        assert_eq!(
            files
                .resolve("views/main.fvui", "../secret.fvui")
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
    }
}
