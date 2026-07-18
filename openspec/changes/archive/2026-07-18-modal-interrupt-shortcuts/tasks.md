## 1. Action Metadata And Public API

- [x] 1.1 Add a public modal shortcut policy with a blocked default and an explicit interrupt value on command actions.
- [x] 1.2 Add ergonomic action builders/accessors for modal interruption and preserve the policy when duplicate action metadata is merged.
- [x] 1.3 Let `Application` install and expose an action registry as a runtime shortcut source, with public facade/prelude exports and API documentation.
- [x] 1.4 Add action-registry unit tests for default policy, opt-in policy, merge behavior, static enablement, and shortcut lookup.

## 2. Runtime Shortcut Routing

- [x] 2.1 Add application-level event dispatch that resolves enabled modal-interrupt shortcuts before popup/modal routing and ordinary registered shortcuts only after normal root routing continues.
- [x] 2.2 Preserve top-level menu precedence outside modals and keep menu/status/window interaction blocked while a modal is active.
- [x] 2.3 Check both static action enablement and dynamic root command availability before emitting a registered shortcut command.
- [x] 2.4 Add deterministic input tests covering interrupt precedence, blocked ordinary shortcuts, disabled interrupt shortcuts, modal-local conflicts, and unchanged menu mnemonic behavior.
- [x] 2.5 Route pointer activation of visible interrupt-action status items above modal confinement while keeping ordinary status items blocked.

## 3. Modal Command Propagation

- [x] 3.1 Audit every application modal execution path and specialized `begin_modal`/`run_with_loop` helper for unrelated-command preservation.
- [x] 3.2 Update typed and layered convenience results so an interrupting command is forwarded unchanged rather than converted to accept, cancel, dismissal, or ignored input.
- [x] 3.3 Ensure transactional modal helpers restore their cancellation-state contract before bubbling an interrupting command.
- [x] 3.4 Add helper-level tests proving exact command propagation, modal-child removal, focus restoration, and transactional cleanup across the standard modal helper families.

## 4. Example Integration

- [x] 4.1 Register the `hello_window` quit shortcut through installed action metadata with modal interruption enabled instead of relying only on status/menu surface routing.
- [x] 4.2 Remove the example's private colliding quit command identifier and use the canonical application command contract.
- [x] 4.3 Update character selection and other example modal call sites to rebubble returned application commands through the ordinary command handler.
- [x] 4.4 Add example regression tests showing `Alt+Q` interrupts the character dialog while `Alt+F`, `Alt+Y`, and `Alt+W` do not open menus during a modal.
- [x] 4.5 Add a regression test proving the visible Quit status item can interrupt the character dialog by pointer activation.

## 5. Verification And Project Memory

- [x] 5.1 Run formatting, the full test suite, and clippy for all targets and features affected by the change.
- [x] 5.2 Record the modal shortcut policy, interruption semantics, and verification result in `PORT_CONTEXT.md`.
