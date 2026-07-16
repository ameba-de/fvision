## 1. Portable Backend Layout

- [x] 1.1 Express shared FreeBSD keymap C fields through target-independent standard C aliases.
- [x] 1.2 Keep callable FreeBSD ioctl types and operations target-gated without changing native decoder behavior.
- [x] 1.3 Run focused FreeBSD decoder and automatic-host regression tests on the native host.

## 2. No-Built-In-Host Compilation

- [x] 2.1 Make the all-feature workspace compile for `wasm32-unknown-unknown`.
- [x] 2.2 Make the public `custom_driver` example compile for the same target.
- [x] 2.3 Verify unsupported automatic-host detection remains explicit while custom driver APIs remain available.

## 3. Validation And Context

- [x] 3.1 Run workspace formatting, debug/all-target tests, optimized library tests, strict Clippy, warning-denied rustdoc, generated-example execution, and `git diff --check`.
- [x] 3.2 Run strict validation for the active change and all canonical OpenSpec specifications.
- [x] 3.3 Update `PORT_CONTEXT.md`, archive the change, and commit it before starting F-106.
