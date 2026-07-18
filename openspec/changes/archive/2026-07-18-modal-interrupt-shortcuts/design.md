## Context

Root event routing currently transfers control to the active modal subtree before menu-bar, status-line, or other application-shell shortcut handling. This correctly confines pointer, focus, and ordinary command surfaces, but it also means there is no explicit application shortcut tier above a modal. `ActionRegistry` already carries command, key, enabled-state, and presentation metadata, but it is currently used to manufacture surfaces and command-palette entries rather than as an installed runtime shortcut source.

Nested modal helpers stop on the first emitted command and most typed result enums preserve an unrelated command. That is useful infrastructure for interruption, but propagation is inconsistent: callers can discard `Command` variants and a few specialized modal loops ignore unrelated commands altogether.

## Goals / Non-Goals

**Goals:**

- Let an application explicitly mark a registered action shortcut as capable of interrupting a modal.
- Keep ordinary menu mnemonics, menu/status interaction, window commands, and unmarked shortcuts confined by the modal.
- Preserve normal enabled-state checks and deterministic shortcut precedence.
- Unwind modal state before delivering the interrupting command to application code.
- Make every standard modal helper preserve the interrupting command so callers can bubble it consistently.
- Keep the behavior language-neutral enough for future independent ports.

**Non-Goals:**

- Opening or operating application menus behind a modal dialog.
- Executing arbitrary application callbacks re-entrantly while a nested modal loop remains open.
- Making a modal-interrupt shortcut immune to ordinary disabled-command state.
- Redesigning command identifiers, menu/status presentation, backend key decoding, or the `.fvui` action language.
- Automatically classifying particular command numbers, including quit, as modal-interrupting.

## Decisions

### Store modal behavior in registered action metadata

Extend the runtime action metadata with a small policy whose default is `Blocked` and whose opt-in value is `Interrupt`. The existing action hotkey remains the binding governed by this policy. A builder such as `interrupts_modal()` or an explicit policy setter makes the opt-in visible at the registration site.

This is preferred over a hardcoded quit allowlist because applications use custom command identifiers and future ports must be able to express the same behavior. It is also preferred over putting the flag only on `MenuItem` or `StatusItem`, because an application shortcut should not depend on a particular visible surface being installed.

The first version continues to model one canonical runtime hotkey per `CommandAction`. Supporting multiple independently-scoped bindings for one action can be added later without changing the modal policy semantics.

### Install actions as an application runtime source

The application owns an installed `ActionRegistry` in addition to any clones used to construct menu, status, or command-palette surfaces. Public setters/builders install or replace that registry. Registry lookup checks both the action's static enabled flag and the root's dynamic command availability.

Normal event routing keeps existing menu precedence: the root receives the event first, and an installed application shortcut is considered only if normal root routing continues. While a modal is active, the application first checks only enabled `Interrupt` shortcuts; if none match, the event enters the existing modal path and is consumed there.

Pointer activation of a visible status item follows the same policy. The
status line receives a filtered press/drag/release sequence only when the item
maps to an enabled installed `Interrupt` action. Ordinary status items remain
inert behind the modal.

```text
event
  |
  +-- modal active and enabled Interrupt shortcut matches --> command
  |
  +-- root routing -----------------------------------------> modal/menu/widget
  |
  +-- no modal, root continued, registered shortcut matches -> command
```

This makes an explicit modal-interrupt shortcut win over a conflicting modal-local hotkey. An unmarked or disabled shortcut does not intercept the event, so the modal may still use that key locally.

### Interruption unwinds rather than re-enters application handling

An interrupting shortcut emits its command as the terminating command of the current modal loop. The helper removes the modal child and restores focus/rendering state before returning the command. The outer application handler then processes that command through its ordinary path.

This is preferred over invoking the outer callback from inside the nested loop, which would require re-entrant application handlers and make ownership and cleanup substantially harder. The policy is named `Interrupt` rather than merely `Allowed` to make the modal-closing behavior explicit.

### Preserve interruption through every helper layer

Generic modal execution already returns its terminating command. Typed helpers must either expose that command through an existing `Command`/`Bubbled` result or gain an equivalent result. Convenience helpers layered on typed dialogs must forward it unchanged. Transactional helpers that stage or preview state restore their pre-modal state before returning an interrupt command, just as they do on cancellation.

Examples must explicitly rebubble a returned interrupt command into their application command handler. This keeps command ownership visible while preventing a helper-specific wildcard match from silently converting an application command into cancellation.

### Keep command availability and modal shortcut policy orthogonal

`Interrupt` controls routing only. The command must still be statically enabled by its action and dynamically enabled by the current command context. If either check fails, the shortcut is not consumed as an application shortcut. This avoids the misleading interpretation that "always active" means "cannot be disabled."

## Risks / Trade-offs

- **[Caller drops a typed `Command` result]** -> Update all library examples, document the bubbling contract, and test the standard helper families end to end.
- **[Specialized modal loop swallows an interrupt]** -> Audit every `begin_modal`/`run_with_loop` path and require unknown-command preservation or an explicit transactional rollback-and-bubble path.
- **[Shortcut conflict changes dialog behavior]** -> Require explicit `Interrupt` opt-in and define that it has precedence only while enabled; the default remains blocked.
- **[Action registry and visible surfaces drift]** -> Treat the installed registry as behavioral metadata and surfaces as presentation; examples construct both from the same registry where practical.
- **[The word "global" implies in-place execution]** -> Public docs use modal interruption terminology and state that the nested modal is unwound before command handling.

## Migration Plan

The new policy is additive and defaults to existing behavior. Applications opt in per action and install the registry as a runtime shortcut source. The example quit action is migrated to the standard action metadata and its modal helper result handling is corrected. No backend migration is required.

## Open Questions

None. Multiple runtime shortcuts per action and re-entrant in-place global handlers remain possible future extensions rather than blockers for this change.
