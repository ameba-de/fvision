## 1. Timed Input Capability

- [x] 1.1 Add a source-compatible `InputDriver` capability query for reliable bounded event waits and document its contract and safe default.
- [x] 1.2 Opt the built-in Unix, Windows, and deterministic memory/test drivers into timed polling where their implementations satisfy the contract.
- [x] 1.3 Add driver-boundary tests proving opt-in behavior, timeout expiry, and immediate fallback for an existing custom driver.

## 2. Resize Burst Scheduling

- [x] 2.1 Implement resize scheduling with an internal 100 ms trailing quiet period and no intermediate retained-content frames.
- [x] 2.2 Integrate blank-while-resizing coalescing into the shared application loop so ordinary and modal execution apply only the latest stable geometry.
- [x] 2.3 Preserve non-resize event ordering by committing pending geometry before dispatching the first retained keyboard, mouse, focus, close, or other event.
- [x] 2.4 Preserve immediate resize handling unless both timed input and real output blanking are available, and resume periodic presentation after stable geometry is restored.
- [x] 2.5 Add deterministic timeout, blank-count, horizontal, vertical, mixed-size, non-resize interruption, modal-loop, input-fallback, and output-fallback tests.

## 3. Resize-Safe Output Blanking

- [x] 3.1 Add a source-compatible output-driver hook that reports whether it actually blanked the target, with ANSI, native Windows, and memory implementations.
- [x] 3.2 Emit black style, cursor home, and clear for ANSI resize blanking; use native Windows clearing and invalidate retained output state.
- [x] 3.3 Add regressions proving black ANSI blanking controls, output cache invalidation, complete stable repaint, blank counts, and unsupported-output fallback.

## 4. Verification And Project Memory

- [x] 4.1 Run formatting, full debug and release tests, strict Clippy, rustdoc warnings, and strict OpenSpec validation.
- [x] 4.2 Compare synthetic resize-burst relayout/render/blank counts and ANSI blanking controls against the pre-change behavior and record the result.
- [x] 4.3 Manually resize `hello_window` horizontally, vertically, diagonally, rapidly, and continuously in real terminals; confirm clean black suspension, prompt final layout, correct input, and no stale cells.
- [x] 4.4 Record the completed behavior, timing policy, validation, and any platform follow-up in `PORT_CONTEXT.md`.
