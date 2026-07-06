## 1. Component Instance Model And Authoring

- [x] 1.1 Add an optional binding scope/key to `UiComponentInstanceSpec` with builder, accessor, and compatibility-preserving defaults.
- [x] 1.2 Validate binding scope segments as non-empty single semantic key path segments and report invalid scopes through component instance errors.
- [x] 1.3 Extend the text DSL parser to accept scoped component instances while preserving the existing unscoped syntax.
- [x] 1.4 Add parser and builder tests covering scoped instance construction and separation from component property assignments.

## 2. Scope Application During Expansion

- [x] 2.1 Preserve current local component property binding before applying any binding scope prefix.
- [x] 2.2 Apply active component scope prefixes to field and action keys throughout expanded forms, layouts, sections, tabs, and windows.
- [x] 2.3 Compose nested scoped instances as dot-separated key segments and let unscoped nested instances inherit ancestor scopes without adding their own segment.
- [x] 2.4 Ensure unscoped component instances outside scoped ancestors keep current flat mounted keys.

## 3. Mounted Binding And Action Semantics

- [x] 3.1 Ensure tracked action command generation uses scoped action keys so repeated component actions produce distinct modeless commands.
- [x] 3.2 Detect ambiguous scoped mounted field keys and report a mounted UI validation error.
- [x] 3.3 Detect ambiguous scoped mounted action keys when they would resolve to different retained commands or widget identities.
- [x] 3.4 Preserve existing explicit command conflict behavior for tracked mounted actions.

## 4. Verification

- [x] 4.1 Add tests for two instances of the same component exposing distinct `profile.name` and `billing.name` state keys.
- [x] 4.2 Add tests for scoped component actions resolving to distinct `profile.save` and `billing.save` mounted action results.
- [x] 4.3 Add tests for nested scoped components and unscoped children inheriting ancestor scope.
- [x] 4.4 Add tests proving component property binding remains local before scoped keys are exposed.
- [x] 4.5 Run the declarative and app test suites, then run the full test suite if the focused suites pass.
