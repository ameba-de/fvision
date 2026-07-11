## ADDED Requirements

### Requirement: Resize Burst Scheduling
The runtime SHALL blank capable output targets while rapid host resize events are active, SHALL avoid retained relayout and content presentation during unstable dimensions, and SHALL present the final observed size after the burst becomes quiet.

#### Scenario: Short resize burst
- **WHEN** one or more resize events arrive on a host with timed polling and resize blanking support
- **THEN** the runtime blanks the visible output and keeps only the latest observed size
- **AND** it presents the final retained frame after 100 milliseconds without another resize event

#### Scenario: Continuous resize burst
- **WHEN** resize events continue before the 100 millisecond quiet period expires
- **THEN** the runtime keeps the output blank and resets the quiet deadline
- **AND** it does not relayout or present intermediate retained frames

#### Scenario: Non-resize event during a burst
- **WHEN** a keyboard, mouse, focus, close, or other non-resize event arrives while a resize is pending
- **THEN** the runtime applies the latest pending size before dispatching that event
- **AND** the non-resize event is neither discarded nor reordered past another non-resize event

#### Scenario: Host without complete resize suspension
- **WHEN** the input driver lacks reliable timed polling or the output driver cannot blank for resize
- **THEN** each resize event is applied immediately without waiting for a coalescing deadline

#### Scenario: Modal execution
- **WHEN** resize events occur while a modal application loop is active
- **THEN** the same resize scheduling and final-size guarantees apply as in the ordinary application loop
