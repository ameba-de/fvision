## Why

`Surface::new(Size::new(0, height)).rows()` currently panics because the
implementation delegates to slice chunks with a zero chunk width. Public custom
outputs commonly iterate rows, and embedded, minimized, or not-yet-ready hosts
can transiently report a zero width or height. A portable core type must define
these states instead of exposing an accidental Rust panic.

## What Changes

- Define exact row iteration semantics for `0xN`, `Nx0`, and `0x0` surfaces.
- Make empty-axis surface reads, writes, clearing, cloning, and row-oriented
  custom output consumption non-panicking.
- Treat zero-axis host sizes as transient unusable measurements at the
  application boundary.
- Preserve the last non-empty application size across empty initial probes and
  resize events.
- Keep empty resize observations from replacing the latest valid size during a
  coalesced resize burst.
- Add core, custom-output, immediate-resize, and timed-resize regressions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `rendering-model`: define empty-axis surface row semantics.
- `core-runtime`: define application behavior for transient empty host sizes.
- `backend-hosts`: require host size normalization before retained layout and
  output presentation.

## Impact

- Affects `Surface::rows`, application startup/resize normalization, resize
  burst handling, tests, canonical specs, and `PORT_CONTEXT.md`.
- Does not change `Size`, `Surface`, `InputDriver`, or `OutputDriver` public
  method signatures.
- Does not forbid constructing or directly inspecting empty-axis surfaces.
- Does not require custom hosts to invent a non-empty size.
