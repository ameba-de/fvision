## 1. Focused FVUI Showcase

- [x] 1.1 Add a dedicated `fvui_showcase` workspace example with portable `.fvui` source, build-time compilation, generated typed bindings, and an actual interactive application loop
- [x] 1.2 Design the showcase as one coherent responsive developer-tool experience that exercises local declarative state, a typed host action, a host-driven typed update, all three runtime themes, resizing, and clean exit
- [x] 1.3 Give the showcase a sensible initial/minimum terminal size, keyboard and mouse reachability, concise status/help text, and automated tests for its action routing, theme switching, generated API use, and mnemonic uniqueness
- [x] 1.4 Run the showcase locally in all three themes and across representative sizes, then present it for owner review before treating its layout as final
- [x] 1.5 Record non-blocking standard-dialog or widget layout concerns as focused follow-up candidates rather than redesigning shared controls in this change
- [x] 1.6 Add an `Edit File` action that opens the live example in one responsive syntax-highlighted editor window, keeps sample loading synchronized, and makes validation inspect that window while it remains open
- [x] 1.7 Keep automatic button face width and inter-button spacing stable across themes, treating the colored shadow as reserved visual overflow, and left-align the showcase theme controls

## 2. Repository And Submission Narrative

- [x] 2.1 Add a durable root `README.md` with the product problem, audience, feature and architecture overview, first-read `.fvui` example, runtime-versus-build integration, setup, testing, supported-platform scope, project origin, and licensing
- [x] 2.2 Document how Codex and GPT-5.6 accelerated eligible work and distinguish the human owner's product, API, layout, portability, quality, and licensing decisions without overstating model or event contributions
- [x] 2.3 Replace stale Build Week counts with a reproducible baseline/evidence workflow rooted at commit `0bbb906`, group the eligible accomplishments, and generate final range statistics from Git at package time
- [x] 2.4 Prepare reviewed English Devpost draft text covering features, functionality, Developer Tools fit, evaluator testing, technological implementation, design, impact, and idea quality
- [x] 2.5 Prepare a timed demonstration script and shot list under three minutes that shows `.fvui`, generated Rust, interaction, resizing, themes, portability evidence, and spoken Codex/GPT-5.6 collaboration without copyrighted music
- [x] 2.6 Add an explicit human handoff checklist for organization representation, repository/judge access, final URLs, `/feedback` session ID, voice recording, YouTube publication, legal review, and form submission

## 3. Reproducible Evaluation Packages

- [x] 3.1 Define a common `dist` package layout and add small host-native assembly/provenance/checksum scripts or commands without introducing a release service or committing transient binaries
- [x] 3.2 Fix the musl-only timestamp deprecation and any similarly narrow target-build warning that prevents the three documented showcase builds from being warning-clean, preserving runtime behavior
- [ ] 3.3 Build, package, and smoke-test the showcase for `aarch64-apple-darwin`, recording the exact commit, clean-tree state, Rust version, target triple, command, host, package contents, and checksums
- [ ] 3.4 Build and package the showcase as a static `x86_64-unknown-linux-musl` executable, then verify its package and arrange a smoke test on a real x86-64 Linux host without describing musl or x86-64 as the library support boundary
- [ ] 3.5 Prepare the identical Windows x86-64 package process and complete the authoritative build/smoke test on the dedicated Windows host, recording any required runtime dependency and the selected GNU or MSVC target
- [ ] 3.6 Verify all three package names, instructions, license files, build provenance, evidence, executable permissions where applicable, archive checksums, and fallback source-build path are consistent

## 4. Final Readiness Verification

- [x] 4.1 Run formatting, workspace/all-target/all-feature tests, clippy with warnings denied, strict rustdoc, compile-focused public API tests, and `git diff --check`
- [x] 4.2 Run representative target compile checks and separate verified artifact combinations from broader architecture-neutral portability intent in every public claim
- [x] 4.3 Review direct dependencies and bundled licensing material, confirm generated packages contain no secrets or unrelated files, and leave ownership/legal attestations for the authorized human
- [ ] 4.4 Recalculate final eligible Git evidence after the submission candidate is fixed and verify README, Devpost draft, video script, build metadata, and checksums agree
- [x] 4.5 Strictly validate the OpenSpec change and append the implementation, artifact status, manual validation, remaining human actions, and follow-up layout candidates to `PORT_CONTEXT.md`
