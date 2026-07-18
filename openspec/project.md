# FVision Project

## Purpose

FVision is an independently implemented portable text UI framework. It provides
a retained text UI runtime, a portable host and terminal boundary, a standard
widget library, and a higher-level declarative UI layer over those controls.

FVision is inspired by Borland's Turbo Vision library distributed with Turbo
Pascal 6 and by the later Free Pascal implementation. No source code was copied
from either Pascal implementation.

The Rust crate is the reference implementation for later ports to Python,
MISRA-C++, and Ada. The ports should preserve behavior and public concepts, but
do not need to copy Rust module boundaries or internal implementation details.

## Project Context

`PORT_CONTEXT.md` is the chronological project memory. It records discoveries,
manual platform testing, design decisions, and investigation notes. The OpenSpec
files are the curated stable contract extracted from that history.

## Goals

- Provide coherent retained views, focus, commands, dialogs, menus, status
  lines, windows, palettes, and text-cell rendering.
- Provide portable host support for Unix terminals, Linux console, FreeBSD
  console, Windows console, and custom embedded/non-terminal integrations.
- Keep low-level terminal, console, and host details below a stable runtime and
  widget model.
- Provide a declarative UI authoring layer that builds existing controls rather
  than introducing a second widget system.
- Keep the behavior portable enough that future language ports can share a
  manual, examples, and compatibility expectations.

## Non-Goals

- Compatibility with legacy object-streaming and binary-resource formats is out
  of scope for Rust v1.
- OpenSpec should not lock future ports to Rust-specific internal dispatch,
  ownership, or module layout choices.
- Documentation/manual generation is postponed until multiple language versions
  can share a single manual structure.

## Current Status

The Rust implementation already has a retained runtime, core widgets, standard
dialogs, terminal and console backends, runtime palette switching, a text DSL and
builder-based declarative layer, and extensive regression coverage. Remaining
work should be proposed and implemented through OpenSpec changes so future ports
inherit a clean behavioral record.
