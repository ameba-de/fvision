## Context

FVision now has both modern request-object APIs and older Rust convenience
helpers on the `Application` facade. The convenience methods are useful for
compatibility and small Rust programs, but the audit noted that they can obscure
the simpler long-term direction if a new user or a future port starts from the
full facade surface.

## Goals / Non-Goals

**Goals:**

- Define the preferred public API path for examples, manuals, and future ports.
- Keep the Rust compatibility/helper matrix available.
- Make future ports implement semantic builders and request objects before
  considering broad helper matrices.

**Non-Goals:**

- Remove or rename existing Rust helper methods.
- Redesign widgets, rendering, palettes, drivers, or the declarative DSL.
- Decide the final multi-language manual structure.

## Decisions

- The canonical first-read API is semantic builders plus request objects.
  This gives users and future ports a smaller mental model, while still fitting
  option-heavy workflows without long overload-style method growth.
- The Rust compatibility facade remains secondary public API. Removing it would
  create churn without improving runtime quality, and it would not help the
  future ports unless they copied that surface.
- Porting guidance belongs in the public API contract rather than only in the
  chronological context file. `PORT_CONTEXT.md` remains useful evidence, but the
  stable rule belongs in OpenSpec.

## Risks / Trade-offs

- [Risk] Users may still discover the broad Rust facade first. → Mitigate by
  making examples and future manual material use the canonical path.
- [Risk] Future languages may need idiomatic variations. → Mitigate by defining
  the primary path at a behavior/API-shape level rather than as a Rust-only
  method list.
