## MODIFIED Requirements

### Requirement: Retained Widget Tree
The runtime SHALL manage a retained tree of widgets and layout containers with
stable identities, arranged local bounds, parent-child containment, focus
routing, event routing, and z-ordered drawing.

#### Scenario: Child widget coordinates
- **WHEN** a layout container arranges a child widget
- **THEN** the assigned bounds are interpreted relative to the parent content coordinate system
- **AND** rendering and hit testing account for parent clipping and absolute root position

#### Scenario: Stable identity
- **WHEN** a widget is addressed by command routing, focus, declarative binding, or runtime lookup
- **THEN** the address remains stable across unrelated rendering and layout passes

#### Scenario: Root resize
- **WHEN** the terminal changes the root's usable bounds
- **THEN** affected top-level layout subtrees are remeasured and arranged
- **AND** transient coordinate-dependent state is repaired consistently

## ADDED Requirements

### Requirement: Layout-Aware Runtime Mutation
Runtime mutations SHALL report or otherwise propagate whether they changed
layout constraints so that the retained root can schedule layout independently
from ordinary rendering damage.

#### Scenario: Child subtree changes
- **WHEN** a retained child is inserted, removed, replaced, or changes collapsed state
- **THEN** its containing layout is invalidated before the next render

#### Scenario: Render-only event
- **WHEN** an event changes only visual state
- **THEN** ordinary damage is sufficient and no layout pass is required

