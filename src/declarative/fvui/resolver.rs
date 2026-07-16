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

/// Filesystem resolver whose canonical import targets stay within one root.
///
/// Filesystem aliases are accepted when they resolve inside the canonical
/// root. The returned logical source name is the canonical root-relative path,
/// so aliases of one file share compiler identity.
#[derive(Debug, Clone)]
pub struct FileSourceResolver {
    root: PathBuf,
}

impl FileSourceResolver {
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn checked_relative_path(
        &self,
        importing_source: &str,
        requested: &str,
    ) -> io::Result<PathBuf> {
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
        Ok(relative)
    }

    fn canonical_path(
        &self,
        importing_source: &str,
        requested: &str,
    ) -> io::Result<(PathBuf, PathBuf)> {
        let relative = self.checked_relative_path(importing_source, requested)?;
        let root = fs::canonicalize(&self.root)?;
        let path = fs::canonicalize(root.join(relative))?;
        if !path.starts_with(&root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "import escapes the resolver root through a filesystem alias",
            ));
        }
        Ok((root, path))
    }
}

impl SourceResolver for FileSourceResolver {
    fn resolve(&self, importing_source: &str, requested: &str) -> io::Result<(String, String)> {
        let (root, path) = self.canonical_path(importing_source, requested)?;
        let text = fs::read_to_string(&path)?;
        let logical = path
            .strip_prefix(&root)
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

    fn test_root(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("fvision-fvui-resolver-{label}-{unique}"))
    }

    #[test]
    fn filesystem_resolver_uses_importing_file_directory() {
        let root = test_root("nested");
        fs::create_dir_all(root.join("views")).unwrap();
        fs::write(root.join("views/child.fvui"), "fvui 1;").unwrap();

        let resolver = FileSourceResolver::new(&root);
        let (name, text) = resolver.resolve("views/main.fvui", "child.fvui").unwrap();
        assert_eq!(name, "views/child.fvui");
        assert_eq!(text, "fvui 1;");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn filesystem_resolver_preserves_missing_target_errors() {
        let root = test_root("missing");
        fs::create_dir_all(&root).unwrap();

        let error = FileSourceResolver::new(&root)
            .resolve("views/main.fvui", "missing.fvui")
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);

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

    #[cfg(unix)]
    #[test]
    fn filesystem_resolver_rejects_symlink_escapes() {
        use std::os::unix::fs::symlink;

        let root = test_root("escape");
        let outside = test_root("outside");
        fs::create_dir_all(root.join("nested")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.fvui"), "fvui 1;").unwrap();

        symlink(outside.join("secret.fvui"), root.join("direct.fvui")).unwrap();
        symlink(&outside, root.join("outside-dir")).unwrap();
        symlink(root.join("outside-dir"), root.join("chain")).unwrap();

        let resolver = FileSourceResolver::new(&root);
        for requested in [
            "direct.fvui",
            "outside-dir/secret.fvui",
            "chain/secret.fvui",
        ] {
            assert_eq!(
                resolver.resolve("main.fvui", requested).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied,
                "{requested} should be rejected"
            );
        }

        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn filesystem_resolver_allows_in_root_aliases_with_canonical_identity() {
        use std::os::unix::fs::symlink;

        let root = test_root("alias");
        fs::create_dir_all(root.join("actual")).unwrap();
        fs::write(root.join("actual/child.fvui"), "fvui 1;").unwrap();
        symlink(root.join("actual/child.fvui"), root.join("alias.fvui")).unwrap();

        let resolver = FileSourceResolver::new(&root);
        let (alias_name, alias_text) = resolver.resolve("main.fvui", "alias.fvui").unwrap();
        let (actual_name, actual_text) =
            resolver.resolve("main.fvui", "actual/child.fvui").unwrap();
        assert_eq!(alias_name, "actual/child.fvui");
        assert_eq!(alias_name, actual_name);
        assert_eq!(alias_text, actual_text);

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn filesystem_resolver_accepts_a_symlinked_root() {
        use std::os::unix::fs::symlink;

        let container = test_root("root-alias");
        let actual = container.join("actual");
        let alias = container.join("alias");
        fs::create_dir_all(actual.join("views")).unwrap();
        fs::write(actual.join("views/child.fvui"), "fvui 1;").unwrap();
        symlink(&actual, &alias).unwrap();

        let (name, text) = FileSourceResolver::new(&alias)
            .resolve("views/main.fvui", "child.fvui")
            .unwrap();
        assert_eq!(name, "views/child.fvui");
        assert_eq!(text, "fvui 1;");

        fs::remove_dir_all(container).unwrap();
    }
}
