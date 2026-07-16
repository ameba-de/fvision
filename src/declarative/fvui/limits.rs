/// Maximum active nested syntax constructs accepted by canonical `.fvui` 1.0.
pub const MAX_SYNTAX_NESTING: usize = 128;

/// Maximum expanded retained structural depth on one root-to-leaf path.
pub const MAX_CONTROL_DEPTH: usize = 32;

/// Maximum active component instances on one expansion path.
pub const MAX_COMPONENT_EXPANSION_DEPTH: usize = 16;

/// Maximum active imported sources in one chain, including the root source.
pub const MAX_IMPORT_DEPTH: usize = 256;

/// Maximum distinct logical sources in one compilation, including the root.
pub const MAX_SOURCE_COUNT: usize = 4_096;
