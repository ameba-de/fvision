## Why

Interactive terminal resizing currently relayouts and emits a clear-and-full-repaint frame for each observed intermediate size. Even when the individual layout and render passes are fast, the repeated blanking and repainting causes severe visible flicker, especially during vertical resizing.

## What Changes

- Blank capable output targets to black as soon as resizing is detected so the host can only reflow an empty frame while dimensions are changing.
- Coalesce rapid resize events without retained relayout or content repaint, then present only the latest geometry after a 100 ms quiet period.
- Preserve event ordering and never discard keyboard, mouse, focus, close, or other non-resize input while a resize burst is being coalesced.
- Let input drivers report genuinely timed event polling and output drivers report resize blanking support; hosts missing either capability retain immediate, correct resize handling.
- Repaint the complete new surface once after resize stability, invalidating stale output caches so the final frame is complete.
- Add deterministic resize-burst, output, and metric regressions for horizontal, vertical, and mixed resize sequences.
- Keep the 100 ms quiet-period constant internal initially.
- Non-goals: public frame-scheduling configuration, sparse cross-size surface diffs, terminal capability redesign, layout algorithm changes, and background rendering threads.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `core-runtime`: Define blank-while-resizing scheduling, final-size presentation, and non-resize event preservation in the application loop.
- `backend-hosts`: Define additive host-driver capabilities for reliable timed event polling and resize-safe output blanking, with immediate fallback for custom hosts that do not provide them.
- `rendering-model`: Require resize-safe blank output during unstable dimensions and one complete repaint after stability.

## Impact

The application event loop, input/output driver traits, built-in Unix/Windows/memory driver implementations, ANSI renderer resize path, renderer metrics, and related tests are affected. Existing custom drivers remain source-compatible and continue to receive immediate resize handling unless both sides opt into the required behavior. No new dependency is expected.
