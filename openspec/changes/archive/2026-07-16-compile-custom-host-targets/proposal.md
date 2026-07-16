## Why

The advertised custom-host boundary does not currently compile for
`wasm32-unknown-unknown` because unconditional FreeBSD console layout
declarations depend on `libc` aliases that do not exist on a no-OS target.
Portable and embedded-style hosts must be able to use explicit input/output
drivers without acquiring an unrelated built-in terminal dependency.

## What Changes

- Make portable backend decoding and state compile without target-specific
  `libc` aliases.
- Keep FreeBSD ioctl declarations and operations restricted to FreeBSD while
  preserving their exact C layout there.
- Require the library and the existing custom-driver example to compile for a
  maintained target with no built-in terminal host.
- Preserve explicit `Unsupported` behavior when an application requests
  `AutoHostDriver` on such a target.
- Preserve all public custom-driver and built-in-host APIs.
- Do not add a WebAssembly renderer, browser integration, embedded runtime,
  feature-flag matrix, or replacement for platform terminal backends.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `backend-hosts`: require portable custom-host compilation independently of
  built-in terminal availability.
- `quality-portability`: require a maintained no-built-in-host compile gate for
  the Rust reference implementation.

## Impact

- Primarily affects `src/backend/freebsd_console.rs`, cross-target validation,
  backend/portability specs, and `PORT_CONTEXT.md`.
- `InputDriver`, `OutputDriver`, `HostDriver`, `DriverPair`, `AutoHostDriver`,
  and application entry-point signatures remain unchanged.
- The `libc` dependency remains necessary for supported Unix terminal and
  console implementations; this change only removes an accidental no-OS type
  lookup.
