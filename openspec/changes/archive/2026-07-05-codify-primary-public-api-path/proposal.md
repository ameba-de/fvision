## Why

The deep quality audit found that the Rust `Application` facade still exposes a
large compatibility/helper matrix, which can make the intended API style harder
for new users and future ports to identify. Before more ports are started, the
project should explicitly define the preferred public API path without
unnecessarily churning the Rust compatibility surface.

## What Changes

- Treat semantic builders, request objects, and stable prelude/facade imports as
  the primary first-read API shape for examples, manual material, and future
  language ports.
- Keep existing Rust convenience and compatibility helpers available where they
  are already useful.
- Record that future ports should implement the primary API shape first, and
  should add broad compatibility helper matrices only when they are intentionally
  useful for that language.
- Add no platform, palette, widget, DSL, or runtime behavior changes.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `public-api`: clarify that request-object and semantic-builder APIs are the
  canonical documented and porting path, while compatibility helpers may remain
  as secondary convenience APIs.

## Impact

- Affects OpenSpec public API requirements and project/porting guidance.
- Does not require changes to terminal drivers, rendering, widgets, palette
  behavior, or existing Rust compatibility helpers.
