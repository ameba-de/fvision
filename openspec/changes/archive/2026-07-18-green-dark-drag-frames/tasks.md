## 1. Dark Frame Roles

- [x] 1.1 Change primary dark window and dialog dragging-frame foregrounds to the existing dark green role while preserving their family backgrounds, titles, content, icons, shadows, and single-line dragging glyphs.
- [x] 1.2 Apply the same dragging-frame rule to secondary dark windows and alert/secondary dark dialogs without changing active, inactive, classic, or monochrome roles.

## 2. Regression Coverage

- [x] 2.1 Extend theme tests to cover green dragging borders and single-line dragging glyphs for all primary and secondary dark frame families.
- [x] 2.2 Add rendering tests for pointer and keyboard move/resize entry and exit, verifying green single-line border cells during dragging and restoration of the appropriate frame afterward.

## 3. Validation And Project Memory

- [x] 3.1 Run formatting, the full workspace test suite, clippy with warnings denied, rustdoc with warnings denied, strict OpenSpec validation, and `git diff --check`.
- [x] 3.2 Update `PORT_CONTEXT.md` and manually confirm the dark dragging border in a rich terminal before archive; record the real FreeBSD-console check as post-archive platform validation.
