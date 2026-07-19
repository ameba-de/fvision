# FVision

FVision is a portable text UI toolkit for Rust. It combines a retained widget
runtime with responsive layout, three runtime-switchable themes, native console
and terminal drivers, and a standalone declarative language named `.fvui`.

The intended audience is developers building keyboard-friendly tools that must
run in terminals, on native system consoles, or through a completely custom
display and input host. An application can use the built-in drivers or provide
its own `HostDriver`, including for an embedded LCD and buttons.

FVision is currently an unreleased Rust implementation. Its public API and
`.fvui` language are being stabilized before the planned Python, MISRA C++, and
Ada implementations. Those future ports will be independent implementations;
the portable `.fvui` source is the shared UI contract.

## Try The Showcase

Rust 1.96 or newer is required.

```sh
cargo run -p fvision-fvui-showcase
```

The `.fvui` inspector is compiled from
[`showcase.fvui`](examples/fvui_showcase/ui/showcase.fvui). It demonstrates a
responsive dialog, a generated typed Rust API, editable portable source, and
real parser and semantic-analyzer diagnostics. `Edit File` opens the current
source in a responsive syntax-highlighted editor window; validation follows
that live buffer while the window is open. Loading samples and validating them
cross typed actions into Rust; the Details checkbox is a local declarative
assignment. Keyboard, mouse, resizing, and live switching between Classic,
Monochrome, and Dark themes remain available throughout.

The broader `hello_window` example remains the manual regression surface:

```sh
cargo run --example hello_window
```

## FVUI At A Glance

`.fvui` describes interfaces with FVision's existing controls rather than
requiring cell coordinates:

```fvui
fvui 1;

component Greeting {
    in-out property<string> name = "Ada";
    action accepted(string name);

    Dialog shell {
        title: "Greeting";
        width_target: SizeTarget.percent;
        width: 60;
        min_width: 36;
        max_width: 72;

        Column body {
            gap: 1;
            TextInput name { value <=> self.name; }
            Button accept {
                text: "~O~K";
                on activated: self.accepted(self.name);
            }
        }
    }
}

ui { Greeting greeting {} }
```

Rows, columns, grids, fixed and weighted spacers, size targets, limits, and
viewport margins make the final geometry responsive to terminal resizing.
Components can expose typed properties and actions, keep local state, wrap
caller-provided children, and bind observable list or tree models.

## Runtime Or Build Time

The same portable source has two Rust integration paths:

- Runtime loading parses a string or file with
  `fvision::declarative::fvui::prepare_fvui_text` or `prepare_fvui_file`.
- Build-time integration uses the `fvision-build` helper from `build.rs`, then
  `fvision::include_fvui!()` includes generated typed Rust bindings.

Build-time compilation catches syntax, type, binding, component, and action
errors while compiling the application. Runtime loading is useful for tools
that intentionally accept external UI definitions.

## Architecture

- `src/core`: geometry, events, styles, surfaces, text, and layout primitives.
- `src/widgets`: retained controls, dialogs, windows, menus, editors, lists,
  trees, tabs, validation, and standard utility dialogs.
- `src/declarative`: semantic builders plus the parser, validator, normalizer,
  and retained runtime for `.fvui`.
- `fvision-build`: build-time `.fvui` compiler and typed Rust code generator.
- `src/backend`: built-in host detection and terminal/native-console drivers.

Rendering goes through a cell `Surface`. Input is normalized before it reaches
the widget tree. This keeps UI behavior independent from ANSI output, Windows
console APIs, GPM, FreeBSD console integration, or a client-supplied host.

## Platforms And Drivers

The codebase contains built-in paths for:

- ANSI/VT terminal emulators on Unix-like systems;
- Linux virtual consoles, including optional GPM mouse input;
- FreeBSD virtual consoles and terminal emulators;
- Windows Virtual Terminal and native Windows Console input/output; and
- custom input, output, or combined host drivers.

These are architecture-neutral design paths, not a claim that every target
combination has been release-tested. The Build Week evaluator matrix and exact
host validation status are recorded in
[`docs/build-week/README.md`](docs/build-week/README.md).

## Build And Test

```sh
cargo build --workspace --all-targets --all-features
cargo test --workspace --all-targets --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
```

Useful examples include:

- `minimal_declarative`: smallest semantic declarative flow;
- `fvui_file`: runtime file loading;
- `fvui_build`: build-time generation;
- `custom_driver`: application-provided input and output;
- `terminal_detection`: read-only backend diagnostics; and
- `hello_window`: comprehensive widget and platform regression testing.

On Linux virtual consoles, GPM must be installed and configured for mouse
input. Terminal-emulator mouse reporting does not require GPM.

## Project Origin

FVision is inspired by Borland's Turbo Vision library distributed with Turbo
Pascal 6 and by the later Free Pascal implementation. FVision is an independent
implementation: no source code was copied from either Pascal implementation.
Its current architecture, responsive layout system, declarative language, and
platform code were developed as a new Rust project.

The OpenAI Build Week submission focuses on the substantial extension completed
after the recorded pre-event baseline, not on claiming that the entire library
was created during the event. See
[`docs/build-week/EVIDENCE.md`](docs/build-week/EVIDENCE.md) for reproducible
Git evidence and the division between Codex-accelerated work and human product
decisions.

## License

Copyright AMEBA Technologies GmbH & Co. KG.

The Rust implementation is licensed under
[GPL-3.0-only](LICENSE). A separate commercial license for closed-source use is
planned; current contact terms are described in
[`COMMERCIAL-LICENSE.md`](COMMERCIAL-LICENSE.md). No commercial rights are
granted until a written agreement is executed.
