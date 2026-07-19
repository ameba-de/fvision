## Context

FVision's broad `hello_window` example is intentionally a regression and
palette inspection surface. It proves a great deal, but its density and many
unrelated commands make it a weak first product experience. The existing
`examples/fvui_build` package proves that `.fvui` can be translated to Rust and
mounted through generated typed bindings, but it exits after printing mount
information instead of running an interactive UI.

The Build Week submission therefore needs a narrow evaluator path around the
already implemented toolchain. It must be credible for judges who do not build
the project, transparent about the pre-existing foundation, and useful as the
repository's first public entrypoint after the event. The external deadline is
July 21, 2026 at 17:00 Pacific Time. Repository publication, company
authorization, `/feedback`, video recording/upload, and form submission remain
controlled by the project owner.

The verified baseline immediately before the submission window is commit
`0bbb906`. At proposal time, 29 later commits through `e085147` represent
37,086 insertions and 7,018 deletions across 275 files. Those figures are
evidence inputs, not immutable source constants; final packaging must derive
the authoritative range from Git again.

## Goals / Non-Goals

**Goals:**

- Give an evaluator one polished interactive application that demonstrates the
  portable `.fvui` language and its Rust build-time integration.
- Make the repository understandable and testable from its root README.
- Produce truthful, reproducible Build Week evidence and submission drafts.
- Define and assemble no-rebuild packages for macOS ARM64, Linux x86-64, and
  Windows x86-64.
- Keep platform claims precise while preserving FVision's broader
  architecture-neutral Linux and custom-host goals.
- Finish with the same strict quality gates used for the library itself.

**Non-Goals:**

- Redesigning message boxes, file dialogs, standard dialogs, or general widget
  layout. Review findings become later OpenSpec changes unless they prevent the
  showcase from functioning.
- Adding `.fvui` syntax, generated-binding features, controls, themes, terminal
  drivers, or public APIs.
- Replacing `hello_window` as the broad manual regression surface.
- Producing every possible OS/architecture artifact or claiming untested
  glibc, musl, ARM64, x86-64, RISC-V, console, or terminal combinations.
- Writing the postponed multi-language application manual.
- Publishing repositories or binaries, recording/uploading video, invoking
  `/feedback`, accepting contest terms, or making legal representations on the
  project owner's behalf.

## Decisions

### 1. Add a dedicated build-compiled showcase

Create a small workspace example, provisionally `examples/fvui_showcase`, with
one principal `.fvui` document compiled by `fvision-build` and included through
the established generated module mechanism. The Rust host enters the ordinary
application command loop and uses generated typed accessors/callbacks rather
than runtime string lookups for its public component interface.

The showcase will be a self-explanatory `.fvui` inspector using responsive
Row/Column composition. An evaluator can edit or load source, invoke the real
parser and semantic analyzer, and inspect either a normalized-document summary
or structured diagnostics. It will exercise at least:

- one editable source control and one diagnostic model;
- one local assignment that changes visible state;
- one typed action crossing into Rust;
- one host-driven property/model update through generated bindings;
- Classic, Monochrome, and Dark runtime switching;
- a clean close/quit path; and
- resizing above a documented minimum terminal size.

The exact labels and spacing may be refined during implementation, but the
screen should communicate one developer workflow rather than enumerate every
widget. This is preferred over trimming `hello_window`, because that example's
large regression surface remains valuable and should not be made
submission-specific.

The compact source pane remains useful for immediate context, while an
`Edit File` action opens the same live source in a responsive `EditWindow` with
syntax highlighting and full editor behavior. Only one such editor window is
created: activating the action again brings it forward. While it exists,
validation reads its current buffer; closing it makes validation fall back to
the embedded source pane. Loading a sample updates both views so they cannot
silently diverge.

Automatic button geometry is theme-independent. A button's measured width is
the face width (`label + 4` for the standard two side cells); color themes draw
their one-cell right shadow as reserved visual overflow. Linear rows reserve
that trailing cell for buttons in every theme, just as automatic buttons keep
their two-row vertical slot even when Monochrome paints only one row. A
one-cell explicit row gap plus the reserved trailing cell keeps face positions
two cells apart: color uses the reserve for its shadow, while Monochrome leaves
both cells empty. The showcase also keeps the theme selector left-aligned.

### 2. Make README the durable entrypoint and keep event detail separate

Add a root `README.md` that remains useful after Build Week. It will explain
FVision, show a compact `.fvui` example, distinguish runtime loading from
build-time generated Rust, list verified platform categories, provide build and
test commands, link the licenses, and describe the independent project origin.

Event-specific evidence and copy will live under a focused `docs/build-week/`
area or the existing `BUILD_WEEK_SUBMISSION.md`, with separate files for:

- eligible work and reproducible Git commands;
- draft Devpost text;
- evaluator testing instructions; and
- the timed video script/shot list.

This separation avoids turning the permanent README into a contest diary while
still satisfying the requirement that Codex/GPT-5.6 collaboration and human
decisions be visible from the repository entrypoint.

### 3. Generate final evidence from Git instead of freezing a moving HEAD

The tracked evidence document will identify baseline `0bbb906`, explain why it
precedes the submission window, and group eligible accomplishments by commit.
A small read-only evidence command or script will derive the final commit,
dates, count, and diff statistics at package time. Its output is copied into
the staged evaluation package after the submission candidate is committed or
tagged.

This avoids an impossible self-reference where committing a document that
claims to describe final `HEAD` immediately creates another undocumented
commit. The final package's build-provenance file and checksum are the
authoritative immutable evidence for the binary being judged.

### 4. Use one package shape across three explicit targets

Each package is named with product, target, and source revision and contains:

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

The archive and its contents receive SHA-256 checksums. `BUILD-INFO.txt`
records the exact commit, dirty-state check, Rust version, target triple, build
command, and validation host. `dist/` is transient and ignored by Git by
default; release publication can attach the resulting archives later.

The three initial packages are:

- `aarch64-apple-darwin`, built and smoke-tested on the current Apple Silicon
  Mac;
- `x86_64-unknown-linux-musl`, statically linked so the demonstration is not
  coupled to the evaluator distribution's glibc version; and
- `x86_64-pc-windows-*`, built and smoke-tested on the dedicated Windows host,
  using the host's established Rust toolchain rather than requiring a fragile
  macOS cross-linker.

The package text says that these are evaluation artifacts, not the exhaustive
support matrix. The Linux artifact does not make musl the library's preferred
or required C library.

### 5. Prefer simple platform-native packaging over new release infrastructure

Use small repository scripts and documented Cargo commands with standard host
tools. Do not make a new CI provider, package registry, signing service, or
release host a prerequisite for submission. A future public-release change can
add signing, GitHub Releases, crates.io metadata, or a larger architecture
matrix after stable hosting decisions exist.

The macOS and Linux archives can be assembled here. The Windows script and
package contract can be prepared here, but the authoritative `.exe` is built
and tested on the dedicated Windows machine. If the final repository host
offers CI or release attachments, those are optional delivery mechanisms.

### 6. Limit production fixes to blockers and warning cleanliness

The known musl-only `libc::time_t` deprecation should be removed without
changing timestamp behavior, preferably by allowing the `localtime_r` call to
infer the target integer type. Target-specific compile warnings that affect the
three evaluation builds may receive similarly narrow fixes.

Any visual concern that requires changing standard-control layout or behavior
is recorded for a follow-up rather than folded into submission packaging. A
showcase-local arrangement may be adjusted freely because it is example code.

### 7. Optimize submission material for the four equal judging criteria

The draft and video plan will make each criterion visible:

- technological implementation: portable `.fvui`, generated typed Rust,
  retained runtime, platform work, and concrete Codex/GPT-5.6 collaboration;
- design: a coherent runnable showcase and responsive terminal experience;
- potential impact: one UI definition for portable native text applications
  and future standalone language implementations; and
- quality of idea: modern declarative/responsive design applied to terminals,
  constrained consoles, and custom embedded hosts.

The video prioritizes a clear product flow over a feature inventory and stays
below three minutes with spoken explanation and no copyrighted music.

## Risks / Trade-offs

- **The showcase exposes standard-dialog layout weaknesses** -> Keep the
  showcase coherent with existing controls, record non-blocking polish issues,
  and address them in focused post-showcase changes as requested by the owner.
- **A generated binary is mistaken for the project's support boundary** ->
  Label every package by exact target and separate tested artifacts from
  architecture-neutral design intent in README and package instructions.
- **The static Linux executable builds but is not runnable on the evaluator's
  kernel or terminal** -> Smoke-test it on a real x86-64 Linux host and provide
  source-build instructions as a fallback.
- **The Windows package differs from the macOS-authored package contract** ->
  Generate it with the same script inputs and verify file names, build info,
  checksums, startup, input, themes, resizing, and exit on the Windows host.
- **Submission statistics become stale** -> Generate final numeric evidence
  from Git after the candidate revision is fixed; avoid hand-maintaining moving
  counts in permanent prose.
- **README overstates Codex/GPT-5.6 or eligible work** -> Tie claims to dated
  commits and recorded sessions, distinguish Codex implementation from human
  decisions, and require owner review before publication.
- **Deadline pressure expands scope** -> Treat new library features and broad
  layout redesign as non-goals; prioritize runnable artifacts, required text,
  evidence, and video preparation.
- **Packaging scripts become premature release infrastructure** -> Keep them
  small, transparent, host-native, and disposable; defer signing and registry
  publication.

## Migration Plan

1. Add and test the showcase without changing standard widget behavior.
2. Add README and event-specific evidence/draft material.
3. Add package assembly and provenance generation with `dist/` ignored.
4. Fix only target-build blockers and rerun strict workspace gates.
5. Build and smoke-test macOS ARM64 and Linux x86-64 artifacts here.
6. Build and smoke-test the Windows x86-64 artifact on the dedicated host.
7. Freeze the candidate revision, generate final evidence/checksums, and let
   the owner review all public claims.
8. After archive/commit, the owner supplies URLs, `/feedback` ID, organization
   authorization, video, and final submission data.

Rollback is ordinary source reversion: the showcase, documentation, and
packaging additions do not migrate application data or alter a released API.
Generated `dist/` output can be deleted and rebuilt from a verified revision.

## Open Questions

- Which repository/release host will provide the final public or judge-shared
  URLs?
- Will the entry be submitted by AMEBA Technologies GmbH & Co. KG through an
  authorized representative, or by an eligible individual?
- Which representative Codex task will provide the final `/feedback` session
  ID?
- Which YouTube account will publish the narrated demonstration?
- Should the final Windows package use the GNU or MSVC Rust target available on
  the dedicated Windows host? Either is acceptable if the executable and its
  runtime dependencies are packaged and tested correctly.

These questions do not block implementation of the showcase, documentation,
scripts, or macOS/Linux artifacts.
