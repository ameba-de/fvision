## 1. Inventory And Boundaries

- [x] 1.1 Re-run the production unsafe/FFI inventory for `src/backend/*`, `src/widgets/file_dialog_support.rs`, and `src/widgets/status_views.rs`.
- [x] 1.2 Classify each unsafe site by invariant category: pointer/buffer validity, initialized memory, union tag access, signal safety, descriptor ownership, ioctl type match, C string lifetime, or restoration behavior.
- [x] 1.3 Confirm no new behavior change is required before beginning comments; record any discovered behavior issue as a separate follow-up instead of expanding this change.

## 2. Backend Unsafe Boundary Comments

- [x] 2.1 Add local `SAFETY:` comments to Unix terminal/session unsafe sites in `src/backend/unix.rs`.
- [x] 2.2 Add local `SAFETY:` comments to Windows console unsafe sites in `src/backend/windows.rs`.
- [x] 2.3 Add local `SAFETY:` comments to Linux and FreeBSD console ioctl/keymap unsafe sites.
- [x] 2.4 Add local `SAFETY:` comments to GPM, sysmouse, and capability tty-probing unsafe sites.

## 3. Widget Helper Unsafe Boundary Comments

- [x] 3.1 Add local `SAFETY:` comments to local-time FFI in `src/widgets/file_dialog_support.rs`.
- [x] 3.2 Add local `SAFETY:` comments to local-time FFI in `src/widgets/status_views.rs`.

## 4. Review And Validation

- [x] 4.1 Re-scan production unsafe sites and confirm each has a nearby invariant comment or shared helper comment.
- [x] 4.2 Run `cargo fmt --all --check`.
- [x] 4.3 Run `cargo test --quiet`.
- [x] 4.4 Run `cargo clippy --all-targets --all-features -- -D warnings`.
- [x] 4.5 Run `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`.
- [x] 4.6 Run `openspec validate document-unsafe-boundaries --strict`.
- [x] 4.7 Run `openspec validate --all --strict`.

## 5. Handoff

- [x] 5.1 Update `PORT_CONTEXT.md` with a concise note that unsafe-boundary invariants are now documented locally.
- [x] 5.2 Record any behavior issue or platform-specific uncertainty discovered during the pass as a follow-up candidate, not hidden inside this change.
