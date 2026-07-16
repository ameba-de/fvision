## Why

The Rust workspace still advertises LGPL terms and omits its verified Rust
baseline, while the intended product is GPLv3-only source with a separately
available commercial license. Aligning these facts now prevents future users
and independent ports from inheriting incorrect legal or toolchain assumptions.

## What Changes

- License the Rust source distribution under `GPL-3.0-only`.
- Add the canonical GPLv3 text and a concise commercial-licensing notice naming
  AMEBA Technologies GmbH & Co. KG as copyright holder and licensing contact.
- Record that commercial terms are separately negotiated and are not a second
  bundled open-source license.
- Set the Rust workspace packages' minimum supported Rust version to 1.96.
- Keep all packages non-publishable and defer repository, homepage, and hosted
  documentation URLs until public-release infrastructure exists.
- Record the cross-port policy: Rust and Python are planned as GPL-3.0-only
  with commercial licensing available; MISRA-C++ and Ada are planned as
  commercial-only independent implementations.
- Do not draft the commercial contract, publish crates, or create public-release
  documentation in this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-foundation`: Define source-license, commercial-license,
  cross-language licensing, copyright-holder, MSRV, and pre-publication
  metadata policy.

## Impact

The root and `fvision-build` manifests, repository license/notice files,
project-foundation specification, and `PORT_CONTEXT.md` change. Runtime
behavior, public Rust APIs, dependencies, and generated `.fvui` behavior remain
unchanged.
