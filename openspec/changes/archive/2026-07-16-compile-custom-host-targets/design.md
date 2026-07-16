## Context

The backend module intentionally keeps terminal byte decoding separate from OS
session setup. `FreeBsdConsoleInputState` participates in that portable decoder
state, while the FreeBSD keyboard ioctl implementation is already gated to
FreeBSD. The two C-layout keymap structures are not gated, however, and spell
their standard C integer fields through `libc`. On
`wasm32-unknown-unknown`, the `libc` crate does not expose those aliases, so the
crate fails before an application can provide its own host.

The target already has a defined built-in-host policy:
`AutoHostDriver::autodetect()` yields `Unsupported`, fallible startup returns
`io::ErrorKind::Unsupported`, and explicit `InputDriver`/`OutputDriver`
integrations do not need terminal services.

## Goals / Non-Goals

**Goals:**

- Compile the portable library and custom-host integration path on a maintained
  no-OS target.
- Preserve the exact FreeBSD keymap C layout and native console behavior.
- Keep unsupported built-in host selection explicit and fallible.
- Establish a repeatable cross-target compile gate.

**Non-Goals:**

- Implementing a WebAssembly browser, JavaScript, GUI, or embedded host.
- Making ANSI input/output operational on no-OS targets.
- Removing `libc` from Unix terminal and console code.
- Introducing public feature flags or changing driver APIs.

## Decisions

### 1. Use standard C aliases for shared layout declarations

The keymap structures use `core::ffi::{c_uchar, c_uint, c_ushort}` for fields
whose types come from the C language rather than a callable OS API. These
aliases exist on the no-OS target and have the same C ABI meaning used by
FreeBSD.

Replacing the fields with Rust primitives was rejected because the declarations
represent a native C layout and should state that contract directly. Gating the
whole keymap and decoder to FreeBSD was rejected because the decoder state is
deliberately shared and harmless outside FreeBSD.

FreeBSD ioctl requests, descriptors, error handling, and callable FFI remain
inside the existing `target_os = "freebsd"` module and continue to use `libc`
where the OS contract requires it.

### 2. Keep no-built-in-host behavior unchanged

No-OS targets compile `AutoHostDriver`, but automatic detection remains
unsupported. Explicit custom drivers continue through `DriverPair` or the
separate driver APIs. This change removes a compile-time accident; it does not
pretend that a built-in terminal exists.

### 3. Validate both the workspace and an actual custom-host consumer

The maintained gate uses `wasm32-unknown-unknown` because it has no Unix or
Windows cfg and is already installed in the audit environment. Validation
checks the all-feature workspace and explicitly checks the existing
`custom_driver` example for that target. The example proves that public
application, widget, surface, event, and custom-driver APIs type-check together,
not merely that an unused library artifact can be built.

This is a compile gate only. Running the example on wasm is outside scope
because it prints a snapshot through the target's standard library shim and is
not a browser application.

## Risks / Trade-offs

- **[A later platform declaration leaks another OS-only alias]** -> Keep the
  wasm workspace/custom-example commands in the regular quality gate so the
  regression fails immediately.
- **[FreeBSD C layout changes accidentally]** -> Standard C aliases preserve the
  declared types; native tests and future real-host validation remain
  applicable.
- **[Passing wasm is mistaken for a built-in wasm backend]** -> Specs and public
  docs continue to distinguish compilation with custom drivers from
  `AutoHostDriver` runtime support.

## Migration Plan

1. Replace the shared FreeBSD keymap field aliases and test casts.
2. Run focused backend tests on the native host.
3. Run the wasm workspace and custom-driver compile gates.
4. Run normal project validation, update specs/context, archive, and commit.

No caller migration is required.

## Open Questions

None.
