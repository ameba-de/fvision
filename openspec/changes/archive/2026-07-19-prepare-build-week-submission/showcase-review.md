## Showcase Review Checkpoint

The focused `fvui_showcase` implementation is a responsive, resizable `.fvui`
inspector. It lets the user edit or load portable source, invoke FVision's real
parser and semantic analyzer through a generated typed callback, and inspect
success summaries or structured diagnostics in an observable model. `Edit
File` opens the current buffer in one responsive syntax-highlighted editor
window, which remains the validation source until closed. Run it with:

```text
cargo run -p fvision-fvui-showcase
```

The owner reviewed and accepted the dialog shell and corrected shared button
rendering before this checkpoint. Final review should cover the dedicated
editor opening and reuse behavior, highlighted source editing, valid and broken
sample loading, typed Validate action, document summary and diagnostic model
updates, Details visibility, Classic/Monochrome/Dark switching, resizing down
to a 78x25 terminal, mouse access, keyboard focus order, and Quit.

## Follow-up Candidates

- A `TextInput` inside a responsive `Row` required an explicit `height: 1` to
  receive a useful cross-axis allocation. The showcase specifies that height
  locally. A later focused layout change should decide whether editor-like
  controls should expose a one-row intrinsic minimum instead.
- Standard message-box and dialog composition remains deliberately unchanged.
  Any visual findings from the showcase review should become separate focused
  OpenSpec changes unless they prevent evaluation.
