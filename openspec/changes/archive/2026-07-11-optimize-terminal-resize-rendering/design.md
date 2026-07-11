## Context

The application loop renders before each blocking input read. A resize event immediately updates root bounds, recursively reapplies top-level layout, invalidates the root composition cache, and continues to the next loop iteration. During an interactive resize this sequence repeats for many intermediate dimensions.

Unix signal delivery already collapses resize signals that accumulate before one read, but it does not bound frames while the event loop alternates between reading a newly arrived size and rendering it. Windows input records can similarly queue multiple sizes. Custom hosts may not support a real timed or nonblocking input read, despite the existing default timeout method having blocking fallback behavior.

Manual slow-motion recordings exposed a more fundamental terminal behavior: while a primary-screen terminal changes width, it may reflow the old application framebuffer before the application receives and paints the new size. Delaying while old content remains visible produces duplicated status lines, staircase borders, and horizontally wrapped slices of dialogs. Repainting intermediate content also gives the terminal more structured rows to reflow on the next size change.

## Goals / Non-Goals

**Goals:**

- Replace structured application content with a deliberate black blank while dimensions are unstable.
- Avoid retained relayout and content presentation during rapid resize bursts.
- Present the final observed size promptly after resizing becomes quiet.
- Preserve every non-resize event and its ordering relative to the final coalesced geometry.
- Preserve correctness for custom terminal, GUI, memory, and embedded hosts.
- Keep scheduling deterministic and directly testable.

**Non-Goals:**

- Publicly configurable frame timing.
- A general animation or asynchronous rendering scheduler.
- Background threads.
- Sparse diffs between differently sized terminal surfaces.
- Changes to retained layout measurement or arrangement rules.
- Assuming that custom drivers can perform timed reads.

## Decisions

### Use black blanking with a trailing stable-size presentation

After the first resize in a burst, a capable output immediately clears its visible target to black and invalidates retained output state. The loop stores the latest reported size without applying retained layout. Every later resize blanks again, updates the staged size, and resets a 100 ms quiet deadline. The runtime performs one relayout and complete repaint only after the deadline expires.

Blanking is intentionally preferred over periodically repainting during a long drag. Any intermediate content frame could be reflowed into the same staircase artifacts on the next width change. A blank frame contains no application geometry for the terminal to corrupt.

The 100 ms quiet period is an internal constant. It can be tuned later without adding premature public policy.

### Coalesce in the application loop

Resize suspension is a runtime presentation policy, not Unix signal behavior. Keeping it in the shared loop gives Unix ANSI, Windows VT/native console, future GUI hosts, modal loops, and ordinary loops consistent semantics.

The coalescer stores only the latest adjacent resize size. If a non-resize event arrives, the runtime first commits and renders the latest geometry, then dispatches the preserved event against that geometry. Close, focus, keyboard, and mouse events are never dropped or reordered past another non-resize event.

### Opt drivers into reliable timed polling

`InputDriver` gains an additive capability query whose default is false. Built-in drivers that implement timeout semantics return true. `OutputDriver` gains an additive resize-blanking hook that returns whether the target was actually blanked. ANSI and native Windows outputs implement it; custom outputs default to false.

The runtime suspends resize rendering only when timed input and real output blanking are both available. Otherwise it applies resize events immediately. This avoids calling the current blocking timeout fallback as though it were a real timer, does not leave an unblanked custom display frozen for 100 ms, and keeps existing custom drivers source-compatible.

### Blank ANSI output explicitly to black

ANSI output selects indexed black for foreground and background, hides the cursor where supported, homes it, clears the visible screen, and flushes immediately. The operation is repeated for each observed resize so newly exposed rows or columns also receive the black blank. Native Windows uses its console clearing API.

Blanking invalidates the output cache. After stability, the next retained frame therefore follows the existing trustworthy full-repaint path. Terminals that suppress color degrade to their normal blank background; no private terminal mode is required.

### Test scheduling as deterministic state

Integration tests use instrumented memory drivers to verify the requested 100 ms timeout, blank counts, final geometry, event preservation, and immediate fallbacks. ANSI renderer tests inspect black style, home, clear, flush/cache invalidation, and the complete stable repaint.

## Risks / Trade-offs

- [A terminal reflows the previous primary-screen framebuffer before resize delivery] → Blank on the first delivered event and keep only blank content visible throughout the remaining burst; the host-generated frame before delivery is outside application control.
- [A custom driver claims timed polling but blocks] → Document the capability contract clearly; the default remains false and safe.
- [A 100 ms blank interval feels too latent] → Keep the constant centralized and tune it from manual evidence; do not introduce intermediate content frames that recreate reflow artifacts.
- [Periodic widgets interact with a resize burst] → Suspend their presentation until stable geometry is restored; normal periodic handling resumes afterward.
- [A non-resize event arrives during coalescing] → Commit the latest pending geometry before dispatching the event, retaining it locally rather than reading past or dropping it.
- [A monochrome or unusual terminal cannot honor explicit black] → Use its supported default blanking semantics and retain immediate rendering when the output cannot guarantee blanking.

## Migration Plan

No user migration is required. Existing drivers compile unchanged and use immediate resize handling. Built-in drivers opt into timed polling and blanking where supported. The change can be rolled back by disabling either capability opt-in.

## Open Questions

None. Timing values are deliberately internal and may be adjusted after manual testing.
