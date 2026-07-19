# Packaging

Packages are assembled from a clean committed revision. Generated `dist/`
output is intentionally not tracked.

## Candidate Freeze

The commit that archives `freeze-build-week-candidate` is the authoritative
submission candidate. Build every native package from a clean checkout of that
exact revision. If any tracked correction is required afterward, the candidate
is invalid: commit the correction, repeat the complete freeze gate, and rebuild
every affected package.

Before publication, exclude every archive whose filename or `BUILD-INFO.txt`
does not identify the frozen candidate. In particular, the earlier
`fa1544f4` macOS archive is a rehearsal artifact, not an evaluator package.
Checksums, host-validation observations, repository and video URLs, and final
submission records are generated or owner-controlled evidence and do not move
the tracked candidate revision.

## macOS ARM64

On Apple Silicon macOS:

```sh
./scripts/build-week/package.sh aarch64-apple-darwin --smoke-tested
```

Run the unpackaged release binary before marking the package smoke-tested:

```sh
./target/aarch64-apple-darwin/release/fvision-fvui-showcase
```

## Linux x86-64

On an x86-64 Linux host with the musl target installed:

```sh
rustup target add x86_64-unknown-linux-musl
./scripts/build-week/package.sh x86_64-unknown-linux-musl --smoke-tested
```

The binary is statically linked as an evaluator convenience. FVision also
supports ordinary Linux libc environments through normal native Rust builds.

## Windows x86-64

On the dedicated Windows host with the MSVC target and Visual Studio build
tools available:

```powershell
rustup target add x86_64-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File scripts\build-week\package.ps1 `
  -Target x86_64-pc-windows-msvc -SmokeTested
```

If that host is intentionally configured for GNU Rust instead, pass
`x86_64-pc-windows-gnu` and record any packaged runtime dependency in
`BUILD-INFO.txt`.

## Local Script Verification

`--allow-dirty` / `-AllowDirty` exists only to exercise the packaging process
before the candidate is committed. Do not publish an artifact whose
`BUILD-INFO.txt` reports a dirty tree.
