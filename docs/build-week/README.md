# Build Week Evaluation

FVision is entered in the **Developer Tools** category. The evaluated product is
the portable `.fvui` toolchain and its responsive Rust runtime, demonstrated by
the FVision `.fvui` Inspector.

The official challenge requires a working project, a public video under three
minutes with audio explaining Codex and GPT-5.6 use, a testable repository, a
README, and a representative `/feedback` session ID. The submission deadline is
Tuesday, July 21, 2026 at 5:00 PM Pacific Time (July 22 at 02:00 CEST). See the
[official challenge page](https://openai.devpost.com/) and
[official rules](https://openai.devpost.com/rules).

## Fastest Source Test

With Rust 1.96 or newer:

```sh
cargo run -p fvision-fvui-showcase
```

Inside the application:

1. Read the explanation and activate `Edit File` to open the current `.fvui`
   source in a responsive syntax-highlighted editor window. Press `F6` to
   switch back to the inspector.
2. Edit the source, return to the inspector, and activate `Validate`. Confirm
   the real parser and semantic analyzer report a valid document and show its
   component/control summary.
3. Activate `Broken`, then `Validate`, and confirm the results list shows
   a source location, diagnostic category, and message for `MissingControl`.
4. Load the valid example again and toggle `Details`; the toggle is a local
   `.fvui` assignment with no Rust callback.
5. Switch Classic, Monochrome, and Dark themes, resize the terminal, test
   keyboard and mouse focus, then quit.

The minimum supported showcase viewport is 78 columns by 25 rows.

## No-Rebuild Packages

Each evaluator package uses the same shape:

```text
fvision-showcase-<target>-<revision>/
    fvision-showcase[.exe]
    README.txt
    BUILD-INFO.txt
    BUILD-WEEK-EVIDENCE.txt
    LICENSE
    COMMERCIAL-LICENSE.md
    THIRD-PARTY-NOTICES.md
```

The archive has a neighboring `.sha256` file. Check the hash, extract the
archive, and run `fvision-showcase` (or `fvision-showcase.exe` on Windows) from
an interactive terminal.

## Evaluation Matrix

| Package target | Intended host | Authoritative status |
| --- | --- | --- |
| `aarch64-apple-darwin` | Apple Silicon macOS | Built and smoke-tested on the packaging host before publication |
| `x86_64-unknown-linux-musl` | x86-64 Linux | Built statically; requires a real x86-64 Linux smoke test before publication |
| `x86_64-pc-windows-msvc` | x86-64 Windows | Built and smoke-tested on the dedicated Windows host before publication |

These packages are convenient evaluator artifacts, not the complete FVision
support boundary. The library is not intrinsically tied to musl, x86-64, or a
terminal emulator.

## Submission Documents

- [`EVIDENCE.md`](EVIDENCE.md): baseline, reproducible Git evidence, and the
  Codex/human collaboration boundary.
- [`DEVPOST_DRAFT.md`](DEVPOST_DRAFT.md): reviewed English submission copy.
- [`VIDEO_SCRIPT.md`](VIDEO_SCRIPT.md): timed narration and shot list.
- [`HANDOFF.md`](HANDOFF.md): account, legal, publication, and host-validation
  actions that require the project owner.
- [`HOST_VALIDATION.md`](HOST_VALIDATION.md): final-candidate host result form.
- [`PACKAGING.md`](PACKAGING.md): native build and package commands.

## Dependency Review

The normal dependency graph contains `libc`, `unicode-segmentation`, and
`unicode-width`; Windows additionally uses `windows-sys`, `windows-targets`,
and the selected architecture support crate. The locked versions and their
published manifests were reviewed on July 19, 2026. All declare
`MIT OR Apache-2.0`; evaluator packages include
[`THIRD-PARTY-NOTICES.md`](../../THIRD-PARTY-NOTICES.md) under the MIT option.
Final ownership and competition attestations remain human decisions.
