## 1. Audit Setup

- [x] 1.1 Create `audit-report.md` in the change directory with sections for summary, gates, findings, follow-ups, manual validation, and no-action rationale.
- [x] 1.2 Capture repository/module size context and known high-risk files to guide review focus.
- [x] 1.3 Capture existing OpenSpec quality/portability requirements and note any spec gaps discovered before review starts.

## 2. Baseline Validation Gates

- [x] 2.1 Run `cargo fmt --all --check` and record the result.
- [x] 2.2 Run `cargo test --quiet` and record the result.
- [x] 2.3 Run `cargo test --release --quiet` and record the result.
- [x] 2.4 Run `cargo clippy --all-targets --all-features -- -D warnings` and record the result.
- [x] 2.5 Run `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` and record the result.
- [x] 2.6 Run `openspec validate --all --strict` and record the result.

## 3. Dangerous Construct And Error-Handling Review

- [x] 3.1 Inventory production `unsafe` blocks and classify each by boundary type: libc, Win32, signal handling, ioctl, native packet parsing, or union/initialization access.
- [x] 3.2 Review Unix terminal/session unsafe code for restoration guarantees, signal-safety assumptions, file descriptor handling, and error propagation.
- [x] 3.3 Review Windows console unsafe code for handle validity, mode/table restoration, union access, and timeout/cast assumptions.
- [x] 3.4 Review Linux console, FreeBSD console, GPM, and sysmouse native paths for ioctl constants, packet parsing, coordinate bounds, and host-state restoration.
- [x] 3.5 Review production `panic!`, `unwrap`, and `expect` uses and classify them as invariant-checked, programmer error, recoverable error, or externally-triggerable bug.
- [x] 3.6 Fix or record follow-up findings for any dangerous construct whose invariant is unclear, untested, or externally triggerable.

## 4. Runtime Correctness Review

- [x] 4.1 Review focus routing, modal/modeless lifetime, close semantics, and command dispatch for stale state or unexpected application exit paths.
- [x] 4.2 Review command availability and disabled-state synchronization for redundant traversal, stale enablement, or shortcut/menu/status disagreement.
- [x] 4.3 Review keyboard hotkey handling for collisions, case handling, modifier semantics, terminal limitations, and menu/status consistency.
- [x] 4.4 Review mouse capture, dragging, software pointer overlay, hover, and click routing for stale capture or region mismatch issues.
- [x] 4.5 Review editor/input behavior including undo/redo, cursor export, syntax highlighting, selection, scrollbars, and validation feedback.

## 5. Rendering And Performance Review

- [x] 5.1 Review `Root::render`, render cache invalidation, damage thresholds, and cached surface reuse for stale cells or unnecessary full redraws.
- [x] 5.2 Review backend diff rendering for unnecessary style resets, excessive cursor movement, full repaint fallbacks, and terminal cursor handling.
- [x] 5.3 Review hot widget draw paths for avoidable allocation, cloning, repeated text parsing, or repeated traversal.
- [x] 5.4 Review `WidgetNode` dispatch and route helpers for duplicate traversal or complexity that harms event/render hot paths.
- [x] 5.5 Review large data/control dialogs such as file dialogs, special character dialogs, command palette, color dialog, and change-directory tree for scaling risks.
- [x] 5.6 Record any performance hypothesis separately from measured findings and add a measurement task when evidence is insufficient.

## 6. Portability And Cross-Language Review

- [x] 6.1 Review platform assumptions in terminal detection, terminfo, console capability selection, filesystem handling, locale/Unicode handling, and byte order.
- [x] 6.2 Review musl/Linux, FreeBSD console, macOS terminal, Windows terminal/native console, and memory/custom-host paths for known gaps and manual validation needs.
- [x] 6.3 Review public/custom driver seams to confirm embedded or non-terminal hosts can provide their own I/O without inheriting terminal-specific assumptions.
- [x] 6.4 Review OpenSpec requirements touched by findings and ensure they remain behavior-focused rather than Rust-internal.
- [x] 6.5 Record manual validation tasks for findings that require real Linux console, FreeBSD console, Windows Terminal, native console, or custom host testing.

## 7. API, Complexity, And Test-Quality Review

- [x] 7.1 Review public API and prelude/facade exports for consistency, naming drift, builder/runtime method symmetry, and avoidable verbosity.
- [x] 7.2 Review declarative UI parser/runtime/spec layers for unnecessary complexity, hidden coupling to exact rectangles, or portability-hostile assumptions.
- [x] 7.3 Review largest production modules for accidental complexity, duplicated state-sync logic, and candidates for safe follow-up extraction.
- [x] 7.4 Review tests for behavior focus, overfitting to implementation details, missing regressions for known manual bugs, and platform coverage gaps.
- [x] 7.5 Review examples as user-facing API probes and record any examples that should be simplified, split, or expanded later.

## 8. Findings, Fixes, And Finalization

- [x] 8.1 Triage all findings by severity, category, evidence, suggested action, and disposition.
- [x] 8.2 Apply small low-risk fixes discovered by the audit and add focused regression tests where practical.
- [x] 8.3 Record design-sensitive findings as follow-up OpenSpec change candidates instead of implementing them inside this audit.
- [x] 8.4 Update `PORT_CONTEXT.md` with a concise audit summary, important findings, validation status, and follow-up direction.
- [x] 8.5 Re-run affected targeted tests after fixes.
- [x] 8.6 Re-run the baseline validation gates required by this change.
- [x] 8.7 Run `openspec validate deep-quality-audit --strict`.
- [x] 8.8 Ensure `audit-report.md` has no unresolved placeholder sections before marking the change complete.
