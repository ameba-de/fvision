# Demonstration Script And Shot List

Target duration: 2 minutes 40 seconds. Hard limit: under 3 minutes. Use spoken
audio and no music.

## 0:00-0:18 - Problem

**Shot:** Title, then the `.fvui` inspector running in Dark mode.

**Narration:**
"FVision is a portable declarative text UI toolkit. It replaces fixed terminal
coordinates and language-specific UI files with responsive `.fvui` components
that can run in terminals, native consoles, or a completely custom embedded
host."

## 0:18-0:42 - Portable Source

**Shot:** Open `examples/fvui_showcase/ui/showcase.fvui`. Briefly highlight the
component properties/actions, responsive Dialog size targets, Row/Column
layout, and `validate` handler.

**Narration:**
"This screen lives in a standalone portable file. Rows, columns, weighted
spacers, percentages, and min/max limits replace absolute placement. Typed
properties and actions form the boundary to application code."

## 0:42-1:02 - Compile-Time Rust

**Shot:** Show `build.rs`, `include_fvui!()`, and two or three generated typed
calls in `src/lib.rs`. Run or show the build command.

**Narration:**
"For Rust, `build.rs` translates `.fvui` during compilation. Generated bindings
turn component properties, actions, callbacks, and models into checked Rust
APIs. The same language can also be parsed from a file at runtime."

## 1:02-1:35 - Product Interaction

**Shot:** Activate Edit File, edit the source in the syntax-highlighted editor
window, press F6 to return to the inspector, and validate it. Load the broken sample,
validate again, and show its location, category, and diagnostic message.
Reload the valid sample and toggle Details.

**Narration:**
"The inspector is not a static mock. Edit File opens a real highlighted editor
window, and Validate crosses a generated typed action into Rust and checks its
live buffer with FVision's parser and semantic analyzer. The result returns
through generated properties and an observable diagnostic model. Details is
only a local declarative assignment, so it never needs a host callback."

## 1:35-1:58 - Responsive Themes

**Shot:** Resize narrower and taller, then switch Classic, Monochrome, and Dark.

**Narration:**
"The dialog continuously lays itself out as the terminal changes. All three
themes switch at runtime. Monochrome is designed for one-bit readability, not
just color removal."

## 1:58-2:18 - Portability

**Shot:** Fast cuts of the same project on macOS, a Linux console with its
cell mouse cursor, FreeBSD console, and Windows. Use only footage actually
validated for the final candidate.

**Narration:**
"Below the shared runtime are ANSI terminals, Linux console and GPM, FreeBSD
console support, Windows VT and native Console APIs, plus a public custom-host
boundary for embedded displays."

## 2:18-2:40 - Codex And Scope

**Shot:** `docs/build-week/EVIDENCE.md`, a short Git log, and OpenSpec changes.

**Narration:**
"FVision had a pre-event foundation. From the recorded baseline, Codex helped
complete the portable language, generated bindings, safety hardening, console
work, tests, and this evaluator path. GPT-5.6 drove the final productization and
quality pass. I made the architecture, portability, visual, and licensing
decisions and validated behavior on real hosts."

End on the project name and repository URL supplied by the owner.
