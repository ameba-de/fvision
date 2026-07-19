# OpenAI Build Week Submission Notes

The current evaluator entrypoint and submission material are maintained in
[`docs/build-week/README.md`](docs/build-week/README.md). This file preserves
the initial suitability assessment; numeric evidence below is historical and
must not be used in the final submission. Run
`./scripts/build-week/evidence.sh` for the current Git range.

Status: implementation candidate in progress. The submission deadline is July
21, 2026 at 5:00 PM Pacific Time (July 22 at 02:00 CEST).

Official sources:

- https://openai.devpost.com/
- https://openai.devpost.com/rules
- https://openai.devpost.com/details/faqs

## Assessment

FVision is a strong candidate for the Developer Tools track. It is a working,
non-trivial toolkit built through sustained Codex collaboration, and its
portable `.fvui` language, build-time Rust compiler, typed bindings, responsive
layout system, and native console support form a coherent developer product.

The project predates the submission period. This is permitted, but the entry
must distinguish the earlier baseline from the meaningful work completed after
the submission period opened on July 13, 2026 at 9:00 AM Pacific Time. Judges
evaluate a pre-existing project only on that eligible extension.

The last commit before the submission window was:

```text
0bbb906 Record portable DSL action scope
```

From that baseline through commit `aac7f43`, the repository contains 28 later
commits touching 228 files, with approximately 33,678 insertions and 4,713
deletions. The eligible work includes:

- completion of the portable `.fvui` 1.0 language;
- local assignments;
- build-time `.fvui` to Rust compilation;
- generated typed Rust bindings;
- atomic declarative transactions and import/input hardening;
- custom-host portability work;
- Linux and FreeBSD console palette stabilization;
- modal-interrupting shortcuts; and
- additional theme, rendering, and quality work.

The preferred submission framing is the portable declarative UI toolchain
completed during Build Week, with the earlier toolkit identified as its
pre-existing foundation. The submission must not claim that the entire library
was created during the event.

## Project Origin

FVision is inspired by Borland's Turbo Vision library distributed with Turbo
Pascal 6 and by the later Free Pascal implementation. FVision itself is an
independent implementation: no source code was copied from either Pascal
implementation. Its current codebase and architecture were built in Rust
through the decisions and Codex sessions recorded in this repository.

Current-facing source comments, public documentation, metadata, examples,
tests, and API names describe FVision directly rather than as a source-code
port, implementation dependency, or ongoing compatibility target. Historical
references remain only in `PORT_CONTEXT.md`, archived OpenSpec changes, and Git
history as internal engineering history.

## Submission Requirements

- Enter the Developer Tools track.
- Provide a working project and a clear English project description.
- Provide a public YouTube demonstration of no more than three minutes with
  audio explaining the product, Codex collaboration, and meaningful GPT-5.6
  use.
- Provide a public repository with relevant licensing, or share a private
  repository with `testing@devpost.com` and
  `build-week-event@openai.com`.
- Add a root `README.md` with setup, supported platforms, sample usage, and
  clear testing instructions.
- Document the pre-existing baseline and eligible Build Week changes using
  dated commits and representative Codex session evidence.
- Run `/feedback` in the most representative Codex build task and retain the
  resulting session ID for the submission form.
- Explain where Codex accelerated implementation and where the human made key
  product, engineering, portability, and design decisions.
- Provide a testing path that does not require judges to rebuild the developer
  tool. A prebuilt portable Linux-musl `hello_window` demonstration binary is
  the minimum practical option; additional macOS and Windows builds would make
  the entry easier to evaluate.

Because the project copyright holder is AMEBA Technologies GmbH & Co. KG, the
cleanest entry structure is likely an organization submission with an
authorized individual representative. Confirm that choice and all ownership
statements before submission.

## Recommended Demonstration

The video should make the developer workflow concrete rather than presenting a
feature inventory:

1. State the problem: portable terminal UIs should not require fixed DOS-era
   geometry or language-specific UI definitions.
2. Show one standalone `.fvui` component.
3. Compile it into typed Rust bindings and run it.
4. Resize the terminal and switch among the three built-in themes.
5. Briefly show the same runtime model working across rich terminals and native
   constrained consoles.
6. Show a short Codex/OpenSpec/commit-history view and explain the Build Week
   extension and the important human decisions.

## Remaining Work

- Add the public README and a minimal first-read example.
- Produce judge-friendly prebuilt artifacts.
- Prepare a dated Build Week change summary.
- Record and publish the short demonstration video.
- Prepare the Devpost description and collect the `/feedback` session ID.
- Perform a final security, licensing, ownership, and submission-requirement
  review before the deadline.
