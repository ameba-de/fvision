## 1. Adapter API

- [x] 1.1 Add a mounted action-result helper that copies captured values into a target `FormState`.
- [x] 1.2 Add a mounted action-result helper that updates a `FormData` implementor from captured state and returns the adapter error.
- [x] 1.3 Document that adapter helpers use the captured result state and do not reread widgets.

## 2. Tests And Examples

- [x] 2.1 Add tests for applying captured action-result state into another `FormState`.
- [x] 2.2 Add tests for updating a `FormData` implementor, including error propagation.
- [x] 2.3 Add a test or example showing application code still explicitly matches action keys before applying data.
- [x] 2.4 Update the minimal/modeless declarative example if the helper makes the flow clearer.

## 3. Validation And Context

- [x] 3.1 Update `PORT_CONTEXT.md` with the explicit mounted action data-adapter decision.
- [x] 3.2 Run formatting, relevant declarative tests, full tests, clippy, rustdoc warnings, and OpenSpec validation.
