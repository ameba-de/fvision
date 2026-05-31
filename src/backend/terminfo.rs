use super::capabilities::TerminfoEvidence;

#[cfg(any(unix, test))]
const TERMINFO_MAGIC_16: u16 = 0o432;
#[cfg(any(unix, test))]
const TERMINFO_MAGIC_32: u16 = 0o1036;

// Capability indexes match the Free Pascal terminfo table used by the Pascal
// Free Vision console path. Keep them explicit so this reader stays independent
// of ncurses while still tracking the source model.
#[cfg(any(unix, test))]
const MAX_COLORS: usize = 13;
#[cfg(any(unix, test))]
const CURSOR_INVISIBLE: usize = 13;
#[cfg(any(unix, test))]
const CURSOR_NORMAL: usize = 16;
#[cfg(any(unix, test))]
const CURSOR_VISIBLE: usize = 20;
#[cfg(any(unix, test))]
const ENTER_CA_MODE: usize = 28;
#[cfg(any(unix, test))]
const EXIT_CA_MODE: usize = 40;
#[cfg(any(unix, test))]
const ACS_CHARS: usize = 146;
#[cfg(any(unix, test))]
const ENTER_AM_MODE: usize = 151;
#[cfg(any(unix, test))]
const EXIT_AM_MODE: usize = 152;

#[cfg(unix)]
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[cfg(unix)]
pub(super) fn evidence_for_term(term: &str) -> Option<TerminfoEvidence> {
    let term = sanitize_term(term)?;
    evidence_from_paths(terminfo_paths(term))
}

#[cfg(not(unix))]
pub(super) fn evidence_for_term(_term: &str) -> Option<TerminfoEvidence> {
    None
}

#[cfg(any(unix, test))]
fn evidence_from_compiled_entry(bytes: &[u8]) -> Option<TerminfoEvidence> {
    let entry = CompiledTerminfo::parse(bytes)?;

    let mut evidence = TerminfoEvidence::new();
    if let Some(colors) = entry
        .number(MAX_COLORS)
        .and_then(|value| u16::try_from(value).ok())
    {
        evidence = evidence.with_colors(colors);
    }

    evidence = evidence
        .with_acs(entry.string_present(ACS_CHARS))
        .with_cursor_visibility(
            entry.string_present(CURSOR_INVISIBLE)
                && (entry.string_present(CURSOR_NORMAL) || entry.string_present(CURSOR_VISIBLE)),
        )
        .with_alternate_screen(
            entry.string_present(ENTER_CA_MODE) && entry.string_present(EXIT_CA_MODE),
        )
        .with_autowrap_control(
            entry.string_present(ENTER_AM_MODE) && entry.string_present(EXIT_AM_MODE),
        );

    Some(evidence)
}

#[cfg(unix)]
fn sanitize_term(term: &str) -> Option<&str> {
    let term = term.trim();
    if term.is_empty() || term.contains('/') || term.contains('\0') {
        None
    } else {
        Some(term)
    }
}

#[cfg(unix)]
fn terminfo_paths(term: &str) -> Vec<PathBuf> {
    let terminfo = env::var("TERMINFO").ok();
    let home = env::var("HOME").ok();
    let terminfo_dirs = env::var("TERMINFO_DIRS").ok();

    terminfo_paths_from_env(
        term,
        terminfo.as_deref(),
        home.as_deref(),
        terminfo_dirs.as_deref(),
    )
}

#[cfg(unix)]
fn evidence_from_paths(paths: impl IntoIterator<Item = PathBuf>) -> Option<TerminfoEvidence> {
    paths.into_iter().find_map(|path| {
        fs::read(path)
            .ok()
            .and_then(|bytes| evidence_from_compiled_entry(&bytes))
    })
}

#[cfg(unix)]
fn terminfo_paths_from_env(
    term: &str,
    terminfo: Option<&str>,
    home: Option<&str>,
    terminfo_dirs: Option<&str>,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();

    if let Some(dir) = terminfo
        && !dir.is_empty()
    {
        push_entry_paths(&mut paths, Path::new(&dir), term);
    }

    if let Some(home) = home {
        push_entry_paths(&mut paths, &Path::new(&home).join(".terminfo"), term);
    }

    if let Some(dirs) = terminfo_dirs {
        for dir in dirs.split(':') {
            if dir.is_empty() {
                push_default_entry_paths(&mut paths, term);
            } else {
                push_entry_paths(&mut paths, Path::new(dir), term);
            }
        }
    } else {
        push_default_entry_paths(&mut paths, term);
    }

    paths
}

#[cfg(unix)]
fn push_default_entry_paths(paths: &mut Vec<PathBuf>, term: &str) {
    for dir in [
        "/etc/terminfo",
        "/lib/terminfo",
        "/usr/share/terminfo",
        "/usr/local/share/terminfo",
    ] {
        push_entry_paths(paths, Path::new(dir), term);
    }
}

#[cfg(unix)]
fn push_entry_paths(paths: &mut Vec<PathBuf>, root: &Path, term: &str) {
    if let Some(first) = term.as_bytes().first() {
        paths.push(root.join(format!("{first:x}")).join(term));
        paths.push(root.join(char::from(*first).to_string()).join(term));
    }
    paths.push(root.join(term));
}

#[cfg(any(unix, test))]
struct CompiledTerminfo<'a> {
    bytes: &'a [u8],
    number_width: usize,
    numbers_offset: usize,
    numbers_count: usize,
    strings_offset: usize,
    strings_count: usize,
    string_table_offset: usize,
    string_table_size: usize,
}

#[cfg(any(unix, test))]
impl<'a> CompiledTerminfo<'a> {
    fn parse(bytes: &'a [u8]) -> Option<Self> {
        let header = Header::parse(bytes)?;
        let number_width = match header.magic {
            TERMINFO_MAGIC_16 => 2,
            TERMINFO_MAGIC_32 => 4,
            _ => return None,
        };

        let bools_end = 12usize
            .checked_add(header.names_size)?
            .checked_add(header.booleans_count)?;
        let numbers_offset = align_to_even(bools_end);
        let numbers_size = header.numbers_count.checked_mul(number_width)?;
        let strings_offset = numbers_offset.checked_add(numbers_size)?;
        let strings_size = header.strings_count.checked_mul(2)?;
        let string_table_offset = strings_offset.checked_add(strings_size)?;
        let end = string_table_offset.checked_add(header.string_table_size)?;
        if end > bytes.len() {
            return None;
        }

        Some(Self {
            bytes,
            number_width,
            numbers_offset,
            numbers_count: header.numbers_count,
            strings_offset,
            strings_count: header.strings_count,
            string_table_offset,
            string_table_size: header.string_table_size,
        })
    }

    fn number(&self, index: usize) -> Option<i32> {
        if index >= self.numbers_count {
            return None;
        }
        let offset = self
            .numbers_offset
            .checked_add(index.checked_mul(self.number_width)?)?;
        let value = match self.number_width {
            2 => i32::from(read_i16(self.bytes, offset)?),
            4 => read_i32(self.bytes, offset)?,
            _ => return None,
        };
        (value >= 0).then_some(value)
    }

    fn string_present(&self, index: usize) -> bool {
        if index >= self.strings_count {
            return false;
        }
        let offset = self.strings_offset + index * 2;
        let string_offset = match read_i16(self.bytes, offset) {
            Some(value) if value >= 0 => value as usize,
            _ => return false,
        };
        if string_offset >= self.string_table_size {
            return false;
        }
        let start = self.string_table_offset + string_offset;
        self.bytes[start..self.string_table_offset + self.string_table_size]
            .iter()
            .position(|byte| *byte == 0)
            .is_some_and(|nul| nul > 0)
    }
}

#[cfg(any(unix, test))]
struct Header {
    magic: u16,
    names_size: usize,
    booleans_count: usize,
    numbers_count: usize,
    strings_count: usize,
    string_table_size: usize,
}

#[cfg(any(unix, test))]
impl Header {
    fn parse(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            magic: read_u16(bytes, 0)?,
            names_size: usize::from(read_u16(bytes, 2)?),
            booleans_count: usize::from(read_u16(bytes, 4)?),
            numbers_count: usize::from(read_u16(bytes, 6)?),
            strings_count: usize::from(read_u16(bytes, 8)?),
            string_table_size: usize::from(read_u16(bytes, 10)?),
        })
    }
}

#[cfg(any(unix, test))]
const fn align_to_even(value: usize) -> usize {
    (value + 1) & !1
}

#[cfg(any(unix, test))]
fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes([
        *bytes.get(offset)?,
        *bytes.get(offset + 1)?,
    ]))
}

#[cfg(any(unix, test))]
fn read_i16(bytes: &[u8], offset: usize) -> Option<i16> {
    Some(i16::from_le_bytes([
        *bytes.get(offset)?,
        *bytes.get(offset + 1)?,
    ]))
}

#[cfg(any(unix, test))]
fn read_i32(bytes: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes([
        *bytes.get(offset)?,
        *bytes.get(offset + 1)?,
        *bytes.get(offset + 2)?,
        *bytes.get(offset + 3)?,
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_16_bit_terminfo_entry() {
        let bytes = compiled_entry(TERMINFO_MAGIC_16, 2, 160);
        let evidence = evidence_from_compiled_entry(&bytes).expect("entry parses");

        assert_eq!(evidence, expected_evidence());
    }

    #[test]
    fn parses_minimal_32_bit_terminfo_entry() {
        let bytes = compiled_entry(TERMINFO_MAGIC_32, 4, 160);
        let evidence = evidence_from_compiled_entry(&bytes).expect("entry parses");

        assert_eq!(evidence, expected_evidence());
    }

    #[test]
    fn parses_terminfo_entry_with_odd_boolean_section_padding() {
        let bytes = compiled_entry_with_booleans(TERMINFO_MAGIC_16, 2, 160, 2);
        let bools_end = 12 + b"fixture|test\0".len() + 2;
        assert_ne!(bools_end % 2, 0);

        let evidence = evidence_from_compiled_entry(&bytes).expect("entry parses");

        assert_eq!(evidence, expected_evidence());
    }

    #[test]
    fn canceled_terminfo_strings_do_not_count_as_present() {
        let mut bytes = compiled_entry(TERMINFO_MAGIC_16, 2, 160);
        let acs_slot = string_offset_slot(&bytes, ACS_CHARS);
        write_i16(&mut bytes, acs_slot, -2);

        let evidence = evidence_from_compiled_entry(&bytes).expect("entry parses");

        assert_eq!(evidence, expected_evidence().with_acs(false));
    }

    #[test]
    fn empty_terminfo_strings_do_not_count_as_present() {
        let mut bytes = compiled_entry(TERMINFO_MAGIC_16, 2, 160);
        let acs_slot = string_offset_slot(&bytes, ACS_CHARS);
        write_i16(&mut bytes, acs_slot, 3);

        let evidence = evidence_from_compiled_entry(&bytes).expect("entry parses");

        assert_eq!(evidence, expected_evidence().with_acs(false));
    }

    #[test]
    fn rejects_truncated_terminfo_entry() {
        let mut bytes = compiled_entry(TERMINFO_MAGIC_16, 2, 160);
        bytes.truncate(bytes.len() - 1);

        assert_eq!(evidence_from_compiled_entry(&bytes), None);
    }

    #[cfg(unix)]
    #[test]
    fn terminfo_paths_include_override_home_dirs_and_defaults() {
        let paths = terminfo_paths_from_env(
            "vt100",
            Some("/custom/terminfo"),
            Some("/home/example"),
            Some("/extra/one::/extra/two"),
        );

        assert_eq!(paths[0], PathBuf::from("/custom/terminfo/76/vt100"));
        assert_eq!(paths[1], PathBuf::from("/custom/terminfo/v/vt100"));
        assert_eq!(paths[2], PathBuf::from("/custom/terminfo/vt100"));
        assert_eq!(paths[3], PathBuf::from("/home/example/.terminfo/76/vt100"));
        assert_eq!(paths[4], PathBuf::from("/home/example/.terminfo/v/vt100"));
        assert_eq!(paths[5], PathBuf::from("/home/example/.terminfo/vt100"));
        assert!(paths.contains(&PathBuf::from("/extra/one/76/vt100")));
        assert!(paths.contains(&PathBuf::from("/usr/share/terminfo/76/vt100")));
        assert!(paths.contains(&PathBuf::from("/extra/two/76/vt100")));
    }

    #[cfg(unix)]
    #[test]
    fn evidence_from_paths_skips_unparseable_entries() {
        let root = env::temp_dir().join(format!("fvision-terminfo-paths-{}", std::process::id()));
        let invalid_path = root.join("invalid");
        let valid_path = root.join("valid");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("temp dir created");
        fs::write(&invalid_path, b"not a compiled terminfo entry").expect("invalid entry written");
        fs::write(&valid_path, compiled_entry(TERMINFO_MAGIC_16, 2, 160))
            .expect("valid entry written");

        let evidence =
            evidence_from_paths([invalid_path, valid_path]).expect("later valid entry parses");

        assert_eq!(evidence, expected_evidence());
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn sanitize_term_rejects_empty_and_path_like_names() {
        assert_eq!(sanitize_term(" vt100 "), Some("vt100"));
        assert_eq!(sanitize_term(""), None);
        assert_eq!(sanitize_term("../vt100"), None);
        assert_eq!(sanitize_term("vt100\0alias"), None);
    }

    fn expected_evidence() -> TerminfoEvidence {
        TerminfoEvidence::new()
            .with_colors(256)
            .with_acs(true)
            .with_cursor_visibility(true)
            .with_alternate_screen(true)
            .with_autowrap_control(true)
    }

    fn compiled_entry(magic: u16, number_width: usize, string_count: usize) -> Vec<u8> {
        compiled_entry_with_booleans(magic, number_width, string_count, 1)
    }

    fn compiled_entry_with_booleans(
        magic: u16,
        number_width: usize,
        string_count: usize,
        booleans_count: usize,
    ) -> Vec<u8> {
        let names = b"fixture|test\0";
        let booleans = vec![0u8; booleans_count];
        let bools_end = 12 + names.len() + booleans.len();
        let numbers_offset = align_to_even(bools_end);
        let numbers_count = MAX_COLORS + 1;
        let strings_offset = numbers_offset + numbers_count * number_width;
        let string_table = b"cap\0";
        let string_table_offset = strings_offset + string_count * 2;
        let total = string_table_offset + string_table.len();
        let mut bytes = vec![0u8; total];

        write_u16(&mut bytes, 0, magic);
        write_u16(&mut bytes, 2, names.len() as u16);
        write_u16(&mut bytes, 4, booleans.len() as u16);
        write_u16(&mut bytes, 6, numbers_count as u16);
        write_u16(&mut bytes, 8, string_count as u16);
        write_u16(&mut bytes, 10, string_table.len() as u16);
        bytes[12..12 + names.len()].copy_from_slice(names);
        bytes[12 + names.len()..bools_end].copy_from_slice(&booleans);

        for index in 0..numbers_count {
            write_number(
                &mut bytes,
                numbers_offset + index * number_width,
                number_width,
                -1,
            );
        }
        write_number(
            &mut bytes,
            numbers_offset + MAX_COLORS * number_width,
            number_width,
            256,
        );

        for index in 0..string_count {
            write_i16(&mut bytes, strings_offset + index * 2, -1);
        }
        for index in [
            ACS_CHARS,
            CURSOR_INVISIBLE,
            CURSOR_NORMAL,
            ENTER_CA_MODE,
            EXIT_CA_MODE,
            ENTER_AM_MODE,
            EXIT_AM_MODE,
        ] {
            write_i16(&mut bytes, strings_offset + index * 2, 0);
        }
        bytes[string_table_offset..].copy_from_slice(string_table);

        bytes
    }

    fn string_offset_slot(bytes: &[u8], index: usize) -> usize {
        let entry = CompiledTerminfo::parse(bytes).expect("entry parses");
        entry.strings_offset + index * 2
    }

    fn write_number(bytes: &mut [u8], offset: usize, width: usize, value: i32) {
        match width {
            2 => write_i16(bytes, offset, value as i16),
            4 => bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes()),
            _ => unreachable!("unsupported number width"),
        }
    }

    fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn write_i16(bytes: &mut [u8], offset: usize, value: i16) {
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
}
