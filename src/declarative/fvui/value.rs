use std::{error::Error, fmt};

/// Resolved nominal type identity in a normalized document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(pub u32);

// Built-in nominal types use reserved high IDs so authored declaration IDs
// remain stable when the standard language catalog grows.
pub(crate) const VISIBILITY_TYPE_ID: TypeId = TypeId(u32::MAX - 3);
pub(crate) const ALIGNMENT_TYPE_ID: TypeId = TypeId(u32::MAX - 2);
pub(crate) const BORDER_STYLE_TYPE_ID: TypeId = TypeId(u32::MAX - 1);
pub(crate) const SIZE_TARGET_TYPE_ID: TypeId = TypeId(u32::MAX);

/// Host-side observable model identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelId(pub u64);

/// Fixed language-neutral value type.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortableType {
    Bool,
    Int,
    String,
    Enum(TypeId),
    Optional(Box<PortableType>),
    Record(TypeId),
    Model(Box<PortableType>),
}

/// Typed value crossing the `.fvui` component/host boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiValue {
    Bool(bool),
    Int(i64),
    String(String),
    Enum { ty: TypeId, variant: u32 },
    Optional(Option<Box<UiValue>>),
    Record { ty: TypeId, fields: Vec<UiValue> },
    Model(ModelId),
}

impl UiValue {
    pub fn checked_add(&self, other: &Self) -> Result<Self, ValueError> {
        match (self, other) {
            (Self::Int(left), Self::Int(right)) => left
                .checked_add(*right)
                .map(Self::Int)
                .ok_or(ValueError::IntegerOverflow),
            (Self::String(left), Self::String(right)) => {
                let mut value = String::with_capacity(left.len().saturating_add(right.len()));
                value.push_str(left);
                value.push_str(right);
                Ok(Self::String(value))
            }
            _ => Err(ValueError::TypeMismatch("addition")),
        }
    }

    pub fn checked_sub(&self, other: &Self) -> Result<Self, ValueError> {
        binary_int(self, other, "subtraction", i64::checked_sub)
    }

    pub fn checked_mul(&self, other: &Self) -> Result<Self, ValueError> {
        binary_int(self, other, "multiplication", i64::checked_mul)
    }

    pub fn checked_div(&self, other: &Self) -> Result<Self, ValueError> {
        match (self, other) {
            (Self::Int(_), Self::Int(0)) => Err(ValueError::DivisionByZero),
            (Self::Int(left), Self::Int(right)) => left
                .checked_div(*right)
                .map(Self::Int)
                .ok_or(ValueError::IntegerOverflow),
            _ => Err(ValueError::TypeMismatch("division")),
        }
    }

    pub fn checked_rem(&self, other: &Self) -> Result<Self, ValueError> {
        match (self, other) {
            (Self::Int(_), Self::Int(0)) => Err(ValueError::DivisionByZero),
            (Self::Int(left), Self::Int(right)) => left
                .checked_rem(*right)
                .map(Self::Int)
                .ok_or(ValueError::IntegerOverflow),
            _ => Err(ValueError::TypeMismatch("remainder")),
        }
    }

    pub fn checked_negate(&self) -> Result<Self, ValueError> {
        match self {
            Self::Int(value) => value
                .checked_neg()
                .map(Self::Int)
                .ok_or(ValueError::IntegerOverflow),
            _ => Err(ValueError::TypeMismatch("negation")),
        }
    }

    pub fn to_portable_string(&self) -> Result<String, ValueError> {
        match self {
            Self::Bool(value) => Ok(value.to_string()),
            Self::Int(value) => Ok(value.to_string()),
            Self::String(value) => Ok(value.clone()),
            Self::Optional(None) => Ok(String::new()),
            Self::Optional(Some(value)) => value.to_portable_string(),
            Self::Enum { .. } | Self::Record { .. } | Self::Model(_) => {
                Err(ValueError::UnsupportedConversion("string"))
            }
        }
    }
}

fn binary_int(
    left: &UiValue,
    right: &UiValue,
    operation: &'static str,
    function: fn(i64, i64) -> Option<i64>,
) -> Result<UiValue, ValueError> {
    match (left, right) {
        (UiValue::Int(left), UiValue::Int(right)) => function(*left, *right)
            .map(UiValue::Int)
            .ok_or(ValueError::IntegerOverflow),
        _ => Err(ValueError::TypeMismatch(operation)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError {
    TypeMismatch(&'static str),
    IntegerOverflow,
    DivisionByZero,
    UnsupportedConversion(&'static str),
}

impl fmt::Display for ValueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TypeMismatch(operation) => write!(formatter, "type mismatch during {operation}"),
            Self::IntegerOverflow => formatter.write_str("signed 64-bit integer overflow"),
            Self::DivisionByZero => formatter.write_str("division by zero"),
            Self::UnsupportedConversion(target) => {
                write!(formatter, "value cannot be converted to {target}")
            }
        }
    }
}

impl Error for ValueError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_is_checked_and_target_independent() {
        assert_eq!(
            UiValue::Int(20).checked_add(&UiValue::Int(22)),
            Ok(UiValue::Int(42))
        );
        assert_eq!(
            UiValue::Int(i64::MAX).checked_add(&UiValue::Int(1)),
            Err(ValueError::IntegerOverflow)
        );
        assert_eq!(
            UiValue::Int(1).checked_div(&UiValue::Int(0)),
            Err(ValueError::DivisionByZero)
        );
    }

    #[test]
    fn string_addition_is_unicode_preserving() {
        assert_eq!(
            UiValue::String("Grüße ".into()).checked_add(&UiValue::String("😀".into())),
            Ok(UiValue::String("Grüße 😀".into()))
        );
    }
}
