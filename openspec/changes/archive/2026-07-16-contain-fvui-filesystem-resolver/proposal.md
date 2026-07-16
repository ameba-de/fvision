## Why

`FileSourceResolver` rejects lexical parent traversal but currently follows
symlinks outside its configured root. That violates the resolver boundary and
lets build-time or runtime `.fvui` imports read unintended files while
reporting misleading in-root source identities.

## What Changes

- Define portable containment rules for filesystem-backed `.fvui` imports.
- Resolve the configured root and each existing import target to canonical
  filesystem identities before reading source text.
- Reject imports whose canonical target is outside the canonical resolver root,
  including direct, nested, and chained symlink escapes.
- Allow aliases and symlinks whose canonical target remains inside the root.
- Use the canonical root-relative path as the logical source identity so
  aliases cannot confuse duplicate-source or import-cycle handling.
- Preserve normal missing, unreadable, and malformed-import diagnostics.
- Add focused resolver and compiler regressions for nested imports, in-root
  aliases, root aliases, missing targets, and symlink escape variants.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `fvui-language`: specify containment and source-identity behavior for
  filesystem-backed relative imports.

## Impact

- Primarily affects `src/declarative/fvui/resolver.rs`, resolver/compiler tests,
  the portable `.fvui` language contract, and `PORT_CONTEXT.md`.
- `SourceResolver` and `FileSourceResolver::new` signatures remain unchanged.
- No grammar, component, layout, rendering, backend, palette, or generated
  binding behavior changes.
- No new dependency or platform-specific resolver API is introduced.
