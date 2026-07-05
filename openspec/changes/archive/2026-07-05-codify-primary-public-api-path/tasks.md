## 1. Contract Updates

- [x] 1.1 Add the primary public API path requirement to the stable `public-api` spec.
- [x] 1.2 Record the porting guidance in `PORT_CONTEXT.md` so future language ports start from request objects and semantic builders rather than the full Rust compatibility facade.

## 2. Surface Review

- [x] 2.1 Review introductory examples for places where the broad `Application` helper matrix is presented as the preferred style.
- [x] 2.2 Adjust only first-read/example guidance that conflicts with the primary API path; do not remove existing Rust compatibility helpers.

## 3. Validation

- [x] 3.1 Run OpenSpec validation/status for the change.
- [x] 3.2 Confirm no terminal, rendering, palette, widget, or runtime behavior changes were introduced.
