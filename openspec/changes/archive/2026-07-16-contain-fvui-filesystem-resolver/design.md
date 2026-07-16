## Context

The filesystem resolver currently joins a lexically validated relative import
to its configured root and reads that path directly. A symlink below the root
can therefore redirect the read outside the root. The returned logical name is
still derived from the lexical path, so source identity, duplicate detection,
cycle detection, and diagnostics all describe the escaped file as if it were
contained.

The resolver is used both by runtime loading and by the Rust build helper.
Future standalone ports need the same observable import boundary even though
their canonical-path APIs will differ.

## Goals / Non-Goals

**Goals:**

- Ensure every filesystem-backed imported source resolves to an existing
  canonical target inside the configured canonical root.
- Give all aliases of one in-root source one stable canonical logical name.
- Preserve relative import behavior from the canonical importing source.
- Keep the existing public resolver construction and trait APIs.
- Preserve useful `NotFound`, permission, and other I/O errors.

**Non-Goals:**

- Treating `.fvui` resolution as a race-proof operating-system sandbox against
  concurrent malicious filesystem mutation.
- Changing the host-supplied root document API or requiring it to be loaded
  through `FileSourceResolver`.
- Redesigning memory/resource resolvers or import syntax.
- Adding platform-specific dependencies such as `openat` wrappers.

## Decisions

### 1. Canonicalize both root and target for every filesystem resolution

Before reading an imported source, the resolver canonicalizes its configured
root and the lexically joined target. The target is accepted only when it is a
descendant of, or equal to, the canonical root.

Canonicalization is performed during `resolve`, so the existing infallible
`FileSourceResolver::new` API remains available and missing or inaccessible
roots produce ordinary resolver I/O errors at use time.

Alternative considered: canonicalize only the target and compare it with the
configured lexical root. This fails when the configured root itself contains a
symlink or relative components.

### 2. Read and identify the canonical target

The resolver reads the canonical target path and derives the returned logical
source name by stripping the canonical root. An in-root symlink is therefore
allowed, but it returns the identity of its actual target.

This makes duplicate and cycle handling stable when several import spellings
refer to one file. It also means imports inside a symlinked source are resolved
relative to that source's canonical location, not the alias directory.

Alternative considered: keep the lexical import spelling as source identity.
That would retain alias-dependent cycles and permit one physical source to
appear several times under conflicting logical names.

### 3. Retain lexical rejection before filesystem access

Absolute requests and explicit parent components remain rejected before
canonicalization. This keeps portable import syntax narrow and gives consistent
permission-denied behavior even when a target does not exist.

The canonical containment check is an additional boundary, not a replacement
for the language's relative-path rules.

### 4. Define portable behavior, not one filesystem mechanism

The canonical specification requires implementations to resolve filesystem
identity, reject targets outside the configured root, and return stable
root-relative identity. It does not prescribe Rust's
`std::fs::canonicalize`.

Symlink-specific tests are Unix-gated where creating symlinks is not reliably
available to an unprivileged Windows test process. Portable tests still cover
normal nested resolution, missing files, and root-relative identity.

## Risks / Trade-offs

- **[Canonicalization performs extra filesystem work per import]** -> Import
  loading is already I/O-bound and occurs during compilation/preparation, not
  rendering; correctness takes priority. A future measured cache can preserve
  the same contract.
- **[Aliases change logical diagnostic paths]** -> Canonical identity is
  intentional and prevents duplicate/cycle ambiguity; tests document it.
- **[Filesystem changes between canonicalization and read]** -> This change
  provides portable resolver containment under a stable filesystem, not an
  OS-level adversarial sandbox. Stronger race resistance would require
  platform-specific directory-handle APIs.
- **[Windows path representation differs]** -> Root and target are both
  canonicalized by the same platform API before `starts_with` comparison.

## Migration Plan

1. Add resolver regressions demonstrating direct and chained symlink escape.
2. Canonicalize root and target, enforce containment, and return canonical
   root-relative logical identity.
3. Add in-root alias, root alias, nested import, and missing-target coverage.
4. Run focused resolver/compiler/build-helper tests and the full project gates.
5. Update the canonical specification and `PORT_CONTEXT.md`.

Rollback before release is a normal source revert. No persisted data or source
syntax migration is involved.

## Open Questions

None. Filesystem-backed imports must stay inside their canonical configured
root, while in-root aliases remain valid and share canonical identity.
