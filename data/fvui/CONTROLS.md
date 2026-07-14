# `.fvui` 1.0 Standard Control Catalog

This catalog fixes portable names and semantic families. Detailed property
types/defaults live in executable schemas and normalized fixtures, which must
remain consistent with this document.

## Common Contract

Every applicable control uses the same names:

- `key: string` for stable semantic identity when an authored key is needed.
- `help: int` for help context.
- `enabled: bool` for command/input eligibility.
- `visible: Visibility` where `Visibility` is `visible`, `hidden`, or
  `collapsed`.
- `min_width` / `width` / `max_width` / `width_stretch` and their height
  counterparts for portable axis constraints.
- `grid_row`, `grid_column`, `row_span`, and `column_span` inside `Grid`.

Common runtime impact is consistent: visual values repaint; text or intrinsic
size changes measure/arrange; visibility changes layout/focus/input; enabled
changes focus/input and repaint.

Every declared control event accepts exactly one typed handler: either
`self.action(arguments)` or one local `self.property = expression` assignment.
Assignment targets follow the component property-direction contract and enter
the same retained dependency transaction as host writes and two-way controls.
Statement blocks and arbitrary control or model-field mutation are not control
capabilities. Concise form action rows intentionally remain typed actions.

## Layout And Shells

| Portable type | Rust retained target | Children | Principal properties/events |
| --- | --- | --- | --- |
| `Row` | borderless `BorderBox` | controls | `gap`, `padding`, `align` |
| `Column` | borderless `BorderBox` | controls | `gap`, `padding`, `align` |
| `Grid` | borderless `BorderBox` | controls | `columns`, `gap`, `padding`, `align` |
| `Spacer` | retained spacer | none | `size` or `minimum` + `weight` |
| `BorderBox` | `BorderBox` | controls | `border`, layout properties |
| `Window` | `Window` | one layout root | `title`, `width_target`, `height_target`, axis values/min/max, `viewport_margin`, `resizable` |
| `Dialog` | `Dialog` | one layout root | `title`, `width_target`, `height_target`, axis values/min/max, `viewport_margin`, `resizable` |
| `Section` | `BorderBox` composite | one layout root | `title`, `border` |

`Window` and `Dialog` are semantic shells; authored exact rectangles are not
portable. `Root` is host surface infrastructure and is not a declarative child.

## Text, Labels, And Indicators

| Portable type | Rust retained target | Principal properties/events |
| --- | --- | --- |
| `Text` | `StaticText` | `text`, `wrap`, `alignment` |
| `Label` | `Label` | `text`, `target` |
| `ParamText` | `ParamText` | `template`, typed `arguments` |
| `ColoredText` | `ColoredText` | `text`, semantic spans/style roles |
| `Indicator` | `Indicator` | editor position/status values |

Raw palette indices are not canonical control styling. Portable declarations
use theme/style roles; explicit RGB remains an intentional override where the
underlying control supports it.

## Buttons, Commands, And Inputs

| Portable type | Rust retained target | Principal properties/events |
| --- | --- | --- |
| `Button` | `Button` | `text`, `role`, `default`, `on activated` |
| `BrowseButton` | `BrowseButton` | `text`, `on activated` |
| `CommandIcon` | `CommandIcon` | portable icon/style, `on activated` |
| `TextInput` | `InputLine` | `value`, `maximum`, `password`, validator, `on changed` |
| `IntegerInput` | `InputLong`/validated `InputLine` | `value`, `minimum`, `maximum`, `on changed` |
| `BrowseInput` | `BrowseInputLine` | `value`, browse action, history, `on changed` |
| `FilterInput` | `FilterInput` | `value`, `on changed` |
| `DropDown` | `DropDown` | model/options, `selected`, `on selected` |
| `HistoryTrigger` | `History` | history model/action |

Native validator callbacks are not portable expressions. Standard validators
have typed schemas; application-specific validation is exposed through named
registered services or host actions.

## Choice Clusters

| Portable type | Rust retained target | Principal properties/events |
| --- | --- | --- |
| `RadioGroup` | `RadioButtons` | items/model, `selected`, `on selected` |
| `CheckGroup` | `CheckBoxes` | items/model, checked values, `on changed` |
| `MultiCheckGroup` | `MultiCheckBoxes` | items/model, states, `on changed` |
| `CommandRadioGroup` | `CommandRadioButtons` | command/action items, selection |
| `CommandCheckGroup` | `CommandCheckBoxes` | command/action items, checks |

## Editors And Collections

| Portable type | Rust retained target | Principal properties/events |
| --- | --- | --- |
| `Editor` | `Editor` | `text`, editable/read-only, selection, syntax service, `on changed` |
| `FileEditor` | `FileEditor` | path/content state, syntax service, save action |
| `EditorWindow` | `EditWindow` | shell properties plus editor configuration |
| `List` | `ListBox` | typed model, row text field, selection, scroll, `on selected` |
| `EditList` | `EditListBox` | list model plus edit actions |
| `Tree` | `TreeView` | hierarchical model, row text field, selection, expansion events |

`EditorTabInput` is an editor implementation enum, not a control type.
Syntax-highlighter implementations are named services so each port can supply
the same portable service identity through idiomatic native code.

## Progress And Scrolling

| Portable type | Rust retained target | Principal properties/events |
| --- | --- | --- |
| `Progress` | `ProgressBar` | `minimum`, `maximum`, `value`, optional text |
| `Gauge` | `Gauge` | numeric range/value |
| `PercentGauge` | `PercentGauge` | numeric range/value |
| `BarGauge` | `BarGauge` | numeric range/value |
| `ArrowGauge` | `ArrowGauge` | numeric range/value |
| `SpinnerGauge` | `SpinnerGauge` | frame/value/running state |
| `ScrollArea` | `ScrollArea` | one scrollable child, offsets/range |
| `Scroller` | `Scroller` | viewport/content contract |

Scrollbars and indicators created as composite implementation details are not
authored separately unless a public standalone control contract is added.

## Tabs And Navigation

| Portable type | Rust retained target | Children | Principal properties/events |
| --- | --- | --- | --- |
| `Tabs` | `Tab` | `TabPage` | `active`, render mode, `on changed` |
| `Notebook` | headless `Tab` | `TabPage` | programmatic `active`; no user cycling |
| `TabPage` | `TabPage` | one layout root | `title`, `enabled`, shortcut, default focus |

## Menus And Status Surfaces

| Portable type | Rust retained target | Children/properties |
| --- | --- | --- |
| `MenuBar` | `MenuBar` | `Menu`, root shell placement |
| `Menu` | menu model node | text, nested menu items |
| `MenuItem` | `MenuItem` | text, enabled, shortcut, typed action |
| `StatusLine` | `StatusLine` | `StatusItem`, root shell placement |
| `StatusItem` | `StatusItem` | text, enabled, shortcut, typed action, hint |
| `StatusText` | `StatusText` | text |
| `AppStatusText` | `AppStatusText` | application status text |
| `Clock` | `ClockView` | clock formatting/service |

## Form Sugar

`Form` plus concise `form` syntax normalize to standard `Label`, input/cluster/
dropdown controls, rows/columns, and `Button` actions. Supported concise field
kinds are `text`, `integer`, `checkbox`, `choice`, and `select`. The sugar uses
the same schemas and cannot bypass type, binding, validator, or action checks.

## Portable Custom Controls

A dotted portable type such as `acme.Sparkline` resolves through a supplied
schema/factory registry. The schema must define properties, events, children,
layout measurement, and update impact. Every target using the source must
register the same portable schema, though native implementation code differs.

## Host Services, Not Static Child Controls

These public composites remain host actions or application services in 1.0:

- file/open/save and directory dialogs
- color and special-character dialogs
- command palette and list-management dialogs
- message, input, timed, and status dialogs
- history viewer/window

Their result types, captions, filesystem access, timing, and modal policy are
host workflow concerns. A typed `.fvui` action may invoke them through the
normal application API.

## Internal Or Supporting Types

`Root`, scrollbar options, caption structures, dialog option flags, action
registries, validators/services, syntax-token structures, feedback records,
file information panes, directory list internals, and `WidgetNode` are not
portable authored control types.

The public Rust aliases `Layout`, `ListDialog`, and `ClockView` map to the
catalogued `Row`/`Column`/`Grid`, host-service list dialog, and `Clock`
contracts respectively. `ModalInputLine`, color-field controls, dialog caption
types, and timed/service composites remain implementation or host-workflow
types rather than additional portable child controls.
