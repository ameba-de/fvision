use std::borrow::Cow;

/// The result of validating an input field's current text.
///
/// The validation message is stored for later use by rendering and future
/// dialog/status-line feedback, not just to return a boolean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationResult {
    Valid,
    Invalid(Cow<'static, str>),
}

/// A validator that accepts only characters from a specific allow-list.
///
/// This is the first Rust pass of FV's `TFilterValidator`: it can reject
/// invalid intermediate input while the user types and also validate the
/// whole field at commit time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterValidator {
    valid_chars: String,
    message: Cow<'static, str>,
}

impl FilterValidator {
    #[must_use]
    pub fn new(valid_chars: impl Into<String>) -> Self {
        Self {
            valid_chars: valid_chars.into(),
            message: Cow::Borrowed("Input contains invalid characters."),
        }
    }

    #[must_use]
    pub fn with_message(mut self, message: impl Into<Cow<'static, str>>) -> Self {
        self.message = message.into();
        self
    }

    pub(super) fn validate_input(&self, value: &str) -> bool {
        value.chars().all(|ch| self.valid_chars.contains(ch))
    }

    pub(super) fn validate(&self, value: &str) -> ValidationResult {
        if self.validate_input(value) {
            ValidationResult::Valid
        } else {
            ValidationResult::Invalid(self.message.clone())
        }
    }
}

/// A signed decimal range validator in the spirit of FV's `TRangeValidator`.
///
/// The first Rust pass keeps the parsing rules intentionally narrow and
/// predictable: decimal integers only, permissive intermediate typing, and a
/// strict final range check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeValidator {
    min: i64,
    max: i64,
    message: Cow<'static, str>,
}

impl RangeValidator {
    #[must_use]
    pub fn new(min: i64, max: i64) -> Self {
        Self {
            min,
            max,
            message: Cow::Owned(format!("Value must be between {min} and {max}.")),
        }
    }

    #[must_use]
    pub fn with_message(mut self, message: impl Into<Cow<'static, str>>) -> Self {
        self.message = message.into();
        self
    }

    pub(super) fn validate_input(&self, value: &str) -> bool {
        if value.is_empty() {
            return true;
        }
        if value == "-" {
            return self.min < 0;
        }

        let mut chars = value.chars();
        match chars.next() {
            Some('-') => self.min < 0 && chars.all(|ch| ch.is_ascii_digit()),
            Some(first) => first.is_ascii_digit() && chars.all(|ch| ch.is_ascii_digit()),
            None => true,
        }
    }

    pub(super) fn validate(&self, value: &str) -> ValidationResult {
        match value.parse::<i64>() {
            Ok(number) if (self.min..=self.max).contains(&number) => ValidationResult::Valid,
            _ => ValidationResult::Invalid(self.message.clone()),
        }
    }
}

/// A lookup validator similar to FV's `TStringLookupValidator`.
///
/// This variant does not constrain intermediate typing. It only checks that
/// the final value matches one of the configured entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringLookupValidator {
    values: Vec<String>,
    case_sensitive: bool,
    message: Cow<'static, str>,
}

impl StringLookupValidator {
    #[must_use]
    pub fn new(values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            values: values.into_iter().map(Into::into).collect(),
            case_sensitive: true,
            message: Cow::Borrowed("Value is not in the allowed list."),
        }
    }

    #[must_use]
    pub const fn case_insensitive(mut self) -> Self {
        self.case_sensitive = false;
        self
    }

    #[must_use]
    pub fn with_message(mut self, message: impl Into<Cow<'static, str>>) -> Self {
        self.message = message.into();
        self
    }

    pub(super) fn validate(&self, value: &str) -> ValidationResult {
        let matches = if self.case_sensitive {
            self.values.iter().any(|candidate| candidate == value)
        } else {
            self.values
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(value))
        };

        if matches {
            ValidationResult::Valid
        } else {
            ValidationResult::Invalid(self.message.clone())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PictureStatus {
    Complete(String),
    Incomplete(String),
    Empty,
    Error,
    Syntax,
    Ambiguous(String),
    IncompNoFill(String),
}

/// A first-pass picture validator inspired by FV's `TPXPictureValidator`.
///
/// The Rust port now follows FV's full picture-grammar surface, including:
/// - simple masks (`#`, `?`, `&`, `!`, `@`)
/// - literal characters and `;` escapes
/// - alternatives separated by `,`
/// - optional groups `[...]`
/// - required groups `{...}`
/// - FV-style `*` repetition over the following segment
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureValidator {
    picture: String,
    auto_fill: bool,
    picture_chars: Vec<char>,
    syntax_ok: bool,
    message: Cow<'static, str>,
}

impl PictureValidator {
    #[must_use]
    pub fn new(picture: impl Into<String>, auto_fill: bool) -> Self {
        let picture = picture.into();
        let picture_chars: Vec<char> = picture.chars().collect();
        let syntax_ok = Self::syntax_check(&picture_chars);
        Self {
            picture,
            auto_fill,
            picture_chars,
            syntax_ok,
            message: Cow::Borrowed("Input does not conform to picture."),
        }
    }

    #[must_use]
    pub fn with_message(mut self, message: impl Into<Cow<'static, str>>) -> Self {
        self.message = message.into();
        self
    }

    #[must_use]
    pub fn picture(&self) -> &str {
        &self.picture
    }

    fn syntax_check(picture: &[char]) -> bool {
        if picture.is_empty() {
            return false;
        }

        let Some(last) = picture.last() else {
            return false;
        };
        if *last == ';' {
            return false;
        }
        if *last == '*' && picture.get(picture.len().saturating_sub(2)) != Some(&';') {
            return false;
        }

        let mut bracket_level = 0i32;
        let mut brace_level = 0i32;
        let mut index = 0usize;
        while index < picture.len() {
            match picture[index] {
                '[' => bracket_level += 1,
                ']' => bracket_level -= 1,
                '{' => brace_level += 1,
                '}' => brace_level -= 1,
                ';' => index += 1,
                _ => {}
            }
            index += 1;
        }

        bracket_level == 0 && brace_level == 0
    }

    fn is_complete(result: &PictureStatus) -> bool {
        matches!(
            result,
            PictureStatus::Complete(_) | PictureStatus::Ambiguous(_)
        )
    }

    fn is_incomplete(result: &PictureStatus) -> bool {
        matches!(
            result,
            PictureStatus::Incomplete(_) | PictureStatus::IncompNoFill(_)
        )
    }

    fn match_picture(&self, value: &str, auto_fill: bool) -> PictureStatus {
        if !self.syntax_ok {
            return PictureStatus::Syntax;
        }
        if value.is_empty() {
            return PictureStatus::Empty;
        }

        let mut engine = PictureEngine::new(&self.picture_chars, value);
        let mut result = engine.process(engine.picture.len());

        if !matches!(result, PictureStatus::Error | PictureStatus::Syntax)
            && engine.j < engine.input.len()
        {
            result = PictureStatus::Error;
        }

        if matches!(result, PictureStatus::Incomplete(_)) && auto_fill {
            let mut reprocess = false;
            while engine.i < engine.picture.len()
                && !PictureEngine::is_special(engine.picture[engine.i])
            {
                if engine.picture[engine.i] == ';' {
                    engine.i += 1;
                    if engine.i >= engine.picture.len() {
                        break;
                    }
                }
                engine.input.push(engine.picture[engine.i]);
                engine.i += 1;
                reprocess = true;
            }
            if reprocess {
                engine.i = 0;
                engine.j = 0;
                result = engine.process(engine.picture.len());
                if !matches!(result, PictureStatus::Error | PictureStatus::Syntax)
                    && engine.j < engine.input.len()
                {
                    result = PictureStatus::Error;
                }
            }
        }

        match result {
            PictureStatus::Ambiguous(output) => PictureStatus::Complete(output),
            PictureStatus::IncompNoFill(output) => PictureStatus::Incomplete(output),
            other => other,
        }
    }

    pub(super) fn apply_input(&self, value: &str) -> Option<String> {
        match self.match_picture(value, self.auto_fill) {
            PictureStatus::Complete(output)
            | PictureStatus::Incomplete(output)
            | PictureStatus::Ambiguous(output)
            | PictureStatus::IncompNoFill(output) => Some(output),
            PictureStatus::Empty => Some(String::new()),
            PictureStatus::Error | PictureStatus::Syntax => None,
        }
    }

    pub(super) fn validate(&self, value: &str) -> ValidationResult {
        match self.match_picture(value, false) {
            PictureStatus::Complete(_) | PictureStatus::Empty => ValidationResult::Valid,
            PictureStatus::Incomplete(_)
            | PictureStatus::Error
            | PictureStatus::Syntax
            | PictureStatus::Ambiguous(_)
            | PictureStatus::IncompNoFill(_) => ValidationResult::Invalid(self.message.clone()),
        }
    }
}

#[derive(Debug, Clone)]
struct PictureEngine<'a> {
    picture: &'a [char],
    input: Vec<char>,
    i: usize,
    j: usize,
}

impl<'a> PictureEngine<'a> {
    fn new(picture: &'a [char], value: &str) -> Self {
        Self {
            picture,
            input: value.chars().collect(),
            i: 0,
            j: 0,
        }
    }

    fn is_special(ch: char) -> bool {
        matches!(
            ch,
            '#' | '?' | '&' | '!' | '@' | '*' | '{' | '}' | '[' | ']' | ','
        )
    }

    fn current_output(&self) -> String {
        self.input.iter().collect()
    }

    fn consume(&mut self, ch: char) {
        if self.j < self.input.len() {
            self.input[self.j] = ch;
        } else {
            self.input.push(ch);
        }
        self.j += 1;
        self.i += 1;
    }

    fn to_group_end(&self, mut index: usize, term: usize) -> usize {
        let mut bracket_level = 0i32;
        let mut brace_level = 0i32;
        loop {
            if index != term {
                match self.picture[index] {
                    '[' => bracket_level += 1,
                    ']' => bracket_level -= 1,
                    '{' => brace_level += 1,
                    '}' => brace_level -= 1,
                    ';' => index += 1,
                    '*' => {
                        index += 1;
                        while index < term && self.picture[index].is_ascii_digit() {
                            index += 1;
                        }
                        index = self.to_group_end(index, term);
                        continue;
                    }
                    _ => {}
                }
                index += 1;
            }
            if (bracket_level == 0 && brace_level == 0) || index == term {
                break;
            }
        }
        index
    }

    fn skip_to_comma(&mut self, term: usize) -> bool {
        loop {
            self.i = self.to_group_end(self.i, term);
            if self.i == term || self.picture[self.i] == ',' {
                break;
            }
        }
        if self.i < term && self.picture[self.i] == ',' {
            self.i += 1;
        }
        self.i < term
    }

    fn calc_term(&self, term: usize) -> usize {
        self.to_group_end(self.i, term)
    }

    fn iteration(&mut self, term: usize) -> PictureStatus {
        let mut iteration_count = 0usize;
        self.i += 1;
        while self.i < term && self.picture[self.i].is_ascii_digit() {
            iteration_count = iteration_count * 10 + (self.picture[self.i] as u8 - b'0') as usize;
            self.i += 1;
        }
        if self.i > term {
            return PictureStatus::Syntax;
        }

        let restart_i = self.i;
        let new_term = self.calc_term(term);

        let mut result = PictureStatus::Error;
        if iteration_count != 0 {
            for _ in 0..iteration_count {
                self.i = restart_i;
                result = self.process(new_term);
                if !PictureValidator::is_complete(&result) {
                    if matches!(result, PictureStatus::Empty) {
                        result = PictureStatus::Incomplete(self.current_output());
                    }
                    self.i = new_term;
                    return result;
                }
            }
        } else {
            loop {
                self.i = restart_i;
                result = self.process(new_term);
                if !PictureValidator::is_complete(&result) {
                    break;
                }
            }
            if matches!(result, PictureStatus::Empty | PictureStatus::Error) {
                result = PictureStatus::Ambiguous(self.current_output());
            }
        }

        self.i = new_term;
        result
    }

    fn group(&mut self, term: usize) -> PictureStatus {
        let group_term = self.calc_term(term);
        self.i += 1;
        let result = self.process(group_term.saturating_sub(1));
        if !PictureValidator::is_incomplete(&result) {
            self.i = group_term;
        }
        result
    }

    fn check_complete(&self, mut result: PictureStatus, term: usize) -> PictureStatus {
        let mut index = self.i;
        if PictureValidator::is_incomplete(&result) {
            loop {
                if index >= term {
                    break;
                }
                match self.picture[index] {
                    '[' => index = self.to_group_end(index, term),
                    '*' if index + 1 >= term || !self.picture[index + 1].is_ascii_digit() => {
                        index += 1;
                        index = self.to_group_end(index, term);
                    }
                    _ => break,
                }
                if index == term {
                    result = PictureStatus::Ambiguous(self.current_output());
                    break;
                }
            }
        }
        result
    }

    fn scan(&mut self, term: usize) -> PictureStatus {
        let mut result = PictureStatus::Empty;
        while self.i != term && self.picture[self.i] != ',' {
            if self.j >= self.input.len() {
                return self.check_complete(result, term);
            }

            let ch = self.input[self.j];
            match self.picture[self.i] {
                '#' => {
                    if !ch.is_ascii_digit() {
                        return PictureStatus::Error;
                    }
                    self.consume(ch);
                }
                '?' => {
                    if !ch.is_ascii_alphabetic() {
                        return PictureStatus::Error;
                    }
                    self.consume(ch);
                }
                '&' => {
                    if !ch.is_ascii_alphabetic() {
                        return PictureStatus::Error;
                    }
                    self.consume(ch.to_ascii_uppercase());
                }
                '!' => self.consume(ch.to_ascii_uppercase()),
                '@' => self.consume(ch),
                '*' => {
                    result = self.iteration(term);
                    if !PictureValidator::is_complete(&result) {
                        return result;
                    }
                }
                '{' => {
                    result = self.group(term);
                    if !PictureValidator::is_complete(&result) {
                        return result;
                    }
                }
                '[' => {
                    result = self.group(term);
                    if PictureValidator::is_incomplete(&result) {
                        return result;
                    }
                    if matches!(result, PictureStatus::Error) {
                        result = PictureStatus::Ambiguous(self.current_output());
                    }
                }
                _ => {
                    if self.picture[self.i] == ';' {
                        self.i += 1;
                        if self.i >= term {
                            return PictureStatus::Syntax;
                        }
                    }
                    let expected = self.picture[self.i];
                    if !expected.eq_ignore_ascii_case(&ch) {
                        if ch != ' ' {
                            return PictureStatus::Error;
                        }
                    }
                    self.consume(expected);
                }
            }

            result = if matches!(result, PictureStatus::Ambiguous(_)) {
                PictureStatus::IncompNoFill(self.current_output())
            } else {
                PictureStatus::Incomplete(self.current_output())
            };
        }

        if matches!(result, PictureStatus::IncompNoFill(_)) {
            PictureStatus::Ambiguous(self.current_output())
        } else {
            PictureStatus::Complete(self.current_output())
        }
    }

    fn process(&mut self, term: usize) -> PictureStatus {
        let mut incomplete_seen = false;
        let mut incomplete_i = 0usize;
        let mut incomplete_j = 0usize;
        let mut old_i = self.i;
        let old_j = self.j;

        loop {
            let mut result = self.scan(term);
            if matches!(
                result,
                PictureStatus::Complete(_) | PictureStatus::Ambiguous(_)
            ) && incomplete_seen
                && self.j < incomplete_j
            {
                result = PictureStatus::Incomplete(self.current_output());
                self.j = incomplete_j;
            }

            if matches!(result, PictureStatus::Error | PictureStatus::Incomplete(_)) {
                let final_result = result.clone();
                if !incomplete_seen && matches!(result, PictureStatus::Incomplete(_)) {
                    incomplete_seen = true;
                    incomplete_i = self.i;
                    incomplete_j = self.j;
                }
                self.i = old_i;
                self.j = old_j;
                if !self.skip_to_comma(term) {
                    if incomplete_seen {
                        self.i = incomplete_i;
                        self.j = incomplete_j;
                        return PictureStatus::Incomplete(self.current_output());
                    }
                    return final_result;
                }
                old_i = self.i;
                continue;
            }

            return if matches!(result, PictureStatus::Complete(_)) && incomplete_seen {
                PictureStatus::Ambiguous(self.current_output())
            } else {
                result
            };
        }
    }
}

/// The first-pass validator family for `InputLine`.
///
/// FV has a richer validator hierarchy. Rust now exposes the most useful
/// built-in variants directly while still keeping a `Custom` escape hatch for
/// simple function-based checks.
#[derive(Debug, Clone)]
pub enum InputValidator {
    Custom(fn(&str) -> ValidationResult),
    Filter(FilterValidator),
    Range(RangeValidator),
    StringLookup(StringLookupValidator),
    Picture(PictureValidator),
}

impl InputValidator {
    #[must_use]
    pub const fn custom(validator: fn(&str) -> ValidationResult) -> Self {
        Self::Custom(validator)
    }

    #[must_use]
    pub fn filter(valid_chars: impl Into<String>) -> Self {
        Self::Filter(FilterValidator::new(valid_chars))
    }

    #[must_use]
    pub fn range(min: i64, max: i64) -> Self {
        Self::Range(RangeValidator::new(min, max))
    }

    #[must_use]
    pub fn string_lookup(values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::StringLookup(StringLookupValidator::new(values))
    }

    #[must_use]
    pub fn picture(picture: impl Into<String>, auto_fill: bool) -> Self {
        Self::Picture(PictureValidator::new(picture, auto_fill))
    }

    pub(super) fn apply_input(&self, value: &str) -> Option<String> {
        match self {
            Self::Custom(_) | Self::StringLookup(_) => Some(value.to_string()),
            Self::Filter(validator) => validator.validate_input(value).then(|| value.to_string()),
            Self::Range(validator) => validator.validate_input(value).then(|| value.to_string()),
            Self::Picture(validator) => validator.apply_input(value),
        }
    }

    pub(super) fn validate(&self, value: &str) -> ValidationResult {
        match self {
            Self::Custom(validator) => validator(value),
            Self::Filter(validator) => validator.validate(value),
            Self::Range(validator) => validator.validate(value),
            Self::StringLookup(validator) => validator.validate(value),
            Self::Picture(validator) => validator.validate(value),
        }
    }
}
