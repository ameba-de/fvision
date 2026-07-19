# Devpost Draft

## Project Name

FVision

## Tagline

A portable declarative text UI toolkit for terminals, native consoles, and
custom embedded hosts.

## Category

Developer Tools

## What It Does

FVision lets developers define a responsive interface once in a standalone
`.fvui` file and use that same source across terminal environments and future
independent language implementations. In Rust, `.fvui` can be loaded at runtime
or translated during `build.rs` into typed component properties, actions,
callbacks, and observable-model handles.

The retained runtime provides dialogs, windows, menus, status bars, editors,
lists, trees, tabs, validation, standard utility dialogs, keyboard and mouse
input, and three runtime-switchable themes. Its layout engine uses Rows,
Columns, Grids, fixed gaps, weighted spacers, size percentages, min/max limits,
and viewport margins instead of DOS-era fixed coordinates.

Built-in host paths cover modern ANSI/VT terminals, Linux virtual consoles
with optional GPM, FreeBSD consoles, Windows Virtual Terminal and native
Console APIs. Applications can also replace all input and output handling for
an embedded character display or another custom host.

## The Demonstration

The FVision `.fvui` Inspector is itself defined in portable `.fvui` and
compiled to Rust at build time. An evaluator can edit source, load valid or
deliberately broken examples, and invoke FVision's real parser and semantic
analyzer through a generated typed callback. Rust returns structured source
diagnostics or a normalized-document summary through generated properties and
an observable model. `Edit File` opens the current source in a responsive
syntax-highlighted editor window, and validation follows that live buffer. The
Details checkbox changes local declarative state without entering Rust. Themes
switch live and the dialog responds to terminal resizing.

## How It Was Built

The compiler pipeline parses, resolves imports and components, type-checks
properties and actions, normalizes the document, and either mounts it at
runtime or emits Rust through `fvision-build`. Generated bindings expose typed
component APIs while relying on the same normalized retained runtime as the
runtime-loaded path.

The renderer draws styled grapheme-aware cells into a `Surface`; host drivers
translate normalized events and emit changed cells. Platform-specific console
code remains below the widget and declarative layers.

## Codex And GPT-5.6

FVision had a working pre-event foundation. The eligible Build Week range is
explicitly rooted at commit `0bbb906`. Codex implemented the scoped changes,
tests, console investigations, declarative compiler work, and quality passes
recorded in Git and OpenSpec. GPT-5.6 was used for the final productization:
the coherent showcase, evaluator packages, evidence, documentation, and strict
verification.

The human owner directed the product architecture and made the important
language, layout, portability, palette, licensing, and visual acceptance
decisions. The submission does not claim that the entire pre-existing library
was created during Build Week.

## Design

The project applies modern declarative and responsive UI ideas to a constrained
cell surface without hiding terminal-native strengths. One-bit Monochrome is
structural rather than a grayscale afterthought; Dark uses modern colors;
Classic preserves the high-contrast text UI idiom. All three can change while
an application is running.

The inspector is a complete developer workflow rather than a widget catalog.
It shows source editing, real language validation, local state, typed host
actions, observable diagnostic-model updates, resize, themes, keyboard, and
mouse interaction in one screen.

## Potential Impact

Terminal applications are increasingly important for developer workflows, but
most either hard-code geometry, bind UI definitions to one implementation
language, or assume a rich terminal emulator. FVision aims to let teams keep a
single portable UI definition while choosing Rust today and independent
Python, MISRA C++, or Ada runtimes later. The custom-host boundary also makes
the same control model useful for industrial and embedded character displays.

## Quality Of The Idea

FVision combines a Slint-like portable source language and generated typed API
with native text-mode controls and low-level console portability. It is neither
a web UI rendered in a terminal nor a compatibility wrapper around an older
library. The responsive language, retained runtime, and replaceable host layer
are designed together.

## How To Test

Use the architecture-labeled evaluator archive for macOS ARM64, Linux x86-64,
or Windows x86-64. Verify its neighboring SHA-256 file, extract it, and run
`fvision-showcase` or `fvision-showcase.exe` in an interactive terminal. Source
instructions are in the root README and `docs/build-week/README.md`.

## URLs And Form Fields

- Repository URL: `OWNER_TO_SUPPLY` (pending owner-controlled publication)
- Demonstration video URL: `OWNER_TO_SUPPLY` (pending owner-controlled publication)
- `/feedback` feedback ID (the value Devpost calls the Codex Session ID):
  `019e6429-efa7-7f43-ad0d-3e6b1e5e3296`
