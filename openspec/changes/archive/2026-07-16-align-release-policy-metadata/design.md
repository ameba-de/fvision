## Context

The root `fvision` package and the optional `fvision-build` helper currently
declare `LGPL-2.1-or-later`, have no license files, omit `rust-version`, and are
marked `publish = false`. The intended source release is instead
GPL-3.0-only, with alternative commercial licenses negotiated separately by
AMEBA Technologies GmbH & Co. KG. Public hosting and crate publication are not
ready yet.

## Goals / Non-Goals

**Goals:**

- Make repository and Cargo metadata accurately describe the current Rust
  source license and copyright holder.
- Record the commercial alternative without pretending that an unwritten
  proprietary contract is bundled with the source.
- Establish Rust 1.96 as the workspace's verified MSRV.
- Preserve the deliberate pre-publication state.
- Give future independent ports an unambiguous licensing direction.

**Non-Goals:**

- Drafting commercial contract terms or pricing.
- Publishing either Rust package.
- Inventing repository, homepage, or hosted-documentation URLs.
- Applying Rust Cargo metadata to future independent Python, C++, or Ada
  projects.
- Changing runtime behavior or public APIs.

## Decisions

### 1. Cargo advertises `GPL-3.0-only`

Both publishable library packages use the standard SPDX expression
`GPL-3.0-only`. This describes the license bundled with the source and is
understood by Cargo and license scanners.

The commercial alternative is not expressed as
`GPL-3.0-only OR LicenseRef-Commercial`: no commercial license text is bundled,
and each commercial grant will be a separate agreement. A repository notice
states that alternative commercial licensing is available and that the notice
does not modify the GPL grant.

### 2. The canonical GPL text is stored once at repository root

`LICENSE` contains the unmodified GNU General Public License version 3 text.
Workspace packages use the SPDX `license` field rather than separate
`license-file` paths. The root-level file still ships with source archives and
is the human-readable license text.

### 3. Copyright and commercial availability use a separate notice

`COMMERCIAL-LICENSE.md` names AMEBA Technologies GmbH & Co. KG as copyright
holder, explains the alternative commercial-license path, and explicitly says
that the commercial terms are supplied only through a separate written
agreement.

### 4. MSRV is exact and workspace-consistent

The root package and `fvision-build` set `rust-version = "1.96"`, matching the
toolchain used by the completed audit gates. The non-publishable example may
inherit the practical workspace toolchain without making a package-support
promise.

### 5. Publication and URLs remain deferred

`publish = false` stays in both library manifests. Repository, homepage,
documentation, and readme package fields remain absent until stable public URLs
and release documentation exist; placeholder metadata would be less accurate
than explicit deferral.

## Risks / Trade-offs

- **[GPL text or SPDX metadata diverges]** -> Use the canonical GPLv3 text and
  assert the exact SPDX value in focused manifest checks.
- **[Commercial notice is mistaken for bundled terms]** -> State plainly that
  it is only an availability notice and that a separate signed agreement
  supplies the commercial terms.
- **[Rust 1.96 is higher than the true technical minimum]** -> Treat it as the
  verified support baseline, not a claim that older compilers cannot work.
- **[Future ports copy Rust package metadata blindly]** -> Put the
  cross-language policy in `project-foundation` while keeping Cargo changes
  Rust-specific.

## Migration Plan

1. Add the GPL text and commercial-licensing notice.
2. Align both library manifests and add focused metadata verification.
3. Update the stable project-foundation contract and chronological context.
4. Run package metadata, formatting, tests, lints, docs, cross-target gates,
   license-text checks, and strict OpenSpec validation.
5. Archive and commit the complete release-policy changeset.

Rollback is a normal commit revert because no package is published and no
runtime data migration exists.

## Open Questions

None for this pre-publication change. Commercial contract terms, public URLs,
and publication timing remain intentionally deferred.
