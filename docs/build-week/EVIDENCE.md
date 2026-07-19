# Build Week Evidence

## Scope

FVision existed before OpenAI Build Week. The submission evaluates the
substantial extension completed after the event baseline, not the entire
library history.

The verified last commit before the submission window is:

```text
0bbb906 Record portable DSL action scope
```

The authoritative candidate revision is written into each package's
`BUILD-INFO.txt`. Generate current evidence from Git instead of maintaining a
moving count by hand:

```sh
./scripts/build-week/evidence.sh
```

Equivalent inspection commands are:

```sh
git log --format='%h|%aI|%s' 0bbb906..HEAD
git rev-list --count 0bbb906..HEAD
git diff --shortstat 0bbb906..HEAD
```

## Eligible Accomplishments

The post-baseline range includes these grouped capabilities:

- completed portable `.fvui` 1.0 language semantics;
- local declarative assignments and conditional visible state;
- `.fvui` to Rust compilation during `build.rs`;
- generated typed Rust component properties, models, actions, and callbacks;
- atomic declarative updates and filesystem/input complexity hardening;
- custom-host builds that do not require terminal APIs;
- Linux and FreeBSD native-console keyboard, mouse, glyph, and programmable or
  fixed-palette work;
- Windows Virtual Terminal and native Console integration already present in
  the codebase and included in the final quality matrix;
- modal-interrupting global shortcuts;
- simplified project identity and public API paths;
- removal of a legacy fourth palette mode;
- consistent Classic, Monochrome, and Dark control rendering; and
- the focused responsive showcase, evaluator documentation, and reproducible
  package process in this candidate.

## Codex And GPT-5.6

Codex was the implementation partner throughout the eligible range. It read
the existing Rust architecture and platform source, proposed scoped OpenSpec
changes, implemented and tested them, investigated console behavior, generated
regression tests, and maintained the engineering journal in `PORT_CONTEXT.md`.
GPT-5.6 was used for the final productization and quality pass, including the
release-console showcase, Build Week evidence, evaluator documentation,
packaging, and repository-wide verification.

The repository contains the resulting source, tests, OpenSpec proposals and
archives, and Git history. The project owner ran `/feedback` in the
representative Codex task and received feedback ID
`019e6429-efa7-7f43-ad0d-3e6b1e5e3296`, which is the value requested by the
Devpost form as the `/feedback` Codex Session ID.

## Human Decisions

The project owner made the consequential product and acceptance decisions,
including:

- choosing a portable standalone `.fvui` language shared by future independent
  Rust, Python, MISRA C++, and Ada implementations;
- requiring compile-time Rust generation without making Rust the portable
  language boundary;
- replacing fixed coordinate placement with responsive Row/Column/Grid layout;
- defining fixed and weighted spacer semantics;
- deciding the three-theme model and visually validating palettes on macOS,
  Linux consoles, FreeBSD consoles, and Windows;
- supplying real-console captures and deciding acceptable platform fallbacks;
- requiring complete low-level custom I/O support for embedded displays;
- selecting GPL-3.0-only plus a separately negotiated commercial license for
  the Rust implementation; and
- reviewing visual behavior, scope, submission framing, and every external
  publication or legal action.

Codex accelerated implementation and analysis; it did not supply company
authorization, legal attestations, repository publication, final host smoke
tests, narration, YouTube publication, or Devpost submission.
