//! LON token classification: bare-string eligibility, reserved tokens, and
//! whitespace rules shared by the parser and the writer (port of
//! `lon_syntax.dart`).

const FLAG_HORIZ_WS: u8 = 1 << 0; // ' ', '\t'
const FLAG_LINE_BREAK: u8 = 1 << 1; // '\n', '\v', '\f', '\r'
const FLAG_WHITESPACE: u8 = FLAG_HORIZ_WS | FLAG_LINE_BREAK;
const FLAG_DELIM: u8 = 1 << 2; // whitespace or () , ; [ ] { }
const FLAG_BARE_BAD: u8 = 1 << 3; // control < 0x20, 0x7F, '"', '\', or delim

/// 256-byte ASCII lookup table; non-ASCII entries (`>= 0x80`) are zero.
const ASCII_FLAGS: [u8; 256] = {
    let mut table = [0u8; 256];
    let mut code = 0usize;
    while code < 128 {
        let mut flags = 0u8;
        if code == 0x20 || code == 0x09 {
            flags |= FLAG_HORIZ_WS | FLAG_DELIM | FLAG_BARE_BAD;
        } else if code >= 0x0A && code <= 0x0D {
            flags |= FLAG_LINE_BREAK | FLAG_DELIM | FLAG_BARE_BAD;
        } else if code < 0x20 || code == 0x7F || code == 0x22 || code == 0x5C {
            flags |= FLAG_BARE_BAD;
        } else if matches!(
            code as u8,
            b'(' | b')' | b',' | b';' | b'[' | b']' | b'{' | b'}'
        ) {
            flags |= FLAG_DELIM | FLAG_BARE_BAD;
        }
        table[code] = flags;
        code += 1;
    }
    table
};

/// Code points that must appear as a `\uXXXX` escape inside any quoted
/// string: controls, invisible separators, directional marks, and noncharacters.
pub(crate) fn requires_visibility_escape(rune: u32) -> bool {
    rune < 0x20
        || (0x7F..=0x9F).contains(&rune)
        || (0xFDD0..=0xFDEF).contains(&rune)
        || (rune & 0xFFFE) == 0xFFFE
        || matches!(
            rune,
            0x00AD
                | 0x034F
                | 0x061C
                | 0x180E
                | 0x200B
                | 0x200E
                | 0x200F
                | 0xFEFF
                | 0x2028..=0x202E
                | 0x2060..=0x206F
                | 0xFFF9..=0xFFFB
                | 0x13430..=0x13455
                | 0x1BCA0..=0x1BCA3
                | 0x1D173..=0x1D17A
                | 0xE0000..=0xE007F
        )
}

/// Line-break subset of LON whitespace.
#[inline]
pub(crate) fn is_lon_line_break(code: u32) -> bool {
    if code < 0x80 {
        return (ASCII_FLAGS[code as usize] & FLAG_LINE_BREAK) != 0;
    }
    matches!(code, 0x85 | 0x2028 | 0x2029)
}

/// Horizontal subset of LON whitespace (exact complement of `is_lon_line_break`
/// within `is_lon_whitespace`).
#[inline]
pub(crate) fn is_lon_horizontal_whitespace(code: u32) -> bool {
    if code < 0x80 {
        return (ASCII_FLAGS[code as usize] & FLAG_HORIZ_WS) != 0;
    }
    (0x2000..=0x200A).contains(&code) || matches!(code, 0xA0 | 0x1680 | 0x202F | 0x205F | 0x3000)
}

/// The Unicode whitespace set that separates LON tokens.
#[inline]
pub(crate) fn is_lon_whitespace(code: u32) -> bool {
    if code < 0x80 {
        return (ASCII_FLAGS[code as usize] & FLAG_WHITESPACE) != 0;
    }
    (0x2000..=0x200A).contains(&code)
        || matches!(
            code,
            0x85 | 0xA0 | 0x1680 | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000
        )
}

/// ASCII whitespace bytes (0x09..=0x0D and 0x20), the only ASCII members of
/// the LON whitespace set.
#[inline]
pub(crate) fn is_ascii_lon_whitespace(byte: u8) -> bool {
    (ASCII_FLAGS[byte as usize] & FLAG_WHITESPACE) != 0
}

/// ASCII horizontal whitespace bytes (` ` and `\t`).
#[inline]
pub(crate) fn is_ascii_lon_horizontal_whitespace(byte: u8) -> bool {
    (ASCII_FLAGS[byte as usize] & FLAG_HORIZ_WS) != 0
}

/// ASCII line-break bytes (`\n`, `\v`, `\f`, `\r`).
#[inline]
pub(crate) fn is_ascii_lon_line_break(byte: u8) -> bool {
    (ASCII_FLAGS[byte as usize] & FLAG_LINE_BREAK) != 0
}

/// ASCII bytes that terminate a bare LON token. Every non-ASCII delimiter is
/// Unicode whitespace, so the byte fast path only needs this set.
#[inline]
pub(crate) fn is_ascii_lon_delimiter(byte: u8) -> bool {
    (ASCII_FLAGS[byte as usize] & FLAG_DELIM) != 0
}

/// ASCII bytes that may never appear inside a bare token (controls, DEL, `"`,
/// `\`, whitespace, and structural delimiters).
#[inline]
pub(crate) fn is_ascii_bare_forbidden(byte: u8) -> bool {
    (ASCII_FLAGS[byte as usize] & FLAG_BARE_BAD) != 0
}

/// Tokens matching JSON number syntax, which parse as numbers instead of strings.
pub(crate) fn is_json_number_token(token: &str) -> bool {
    let bytes = token.as_bytes();
    let mut i = if bytes.first() == Some(&b'-') { 1 } else { 0 };

    match bytes.get(i) {
        Some(&b'0') => i += 1,
        Some(&d) if (b'1'..=b'9').contains(&d) => i = digits_end(bytes, i + 1),
        _ => return false,
    }

    if bytes.get(i) == Some(&b'.') {
        i = match bytes.get(i + 1) {
            Some(&d) if d.is_ascii_digit() => digits_end(bytes, i + 2),
            _ => return false,
        };
    }

    if matches!(bytes.get(i), Some(&b'e') | Some(&b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(&b'+') | Some(&b'-')) {
            i += 1;
        }
        i = match bytes.get(i) {
            Some(&d) if d.is_ascii_digit() => digits_end(bytes, i + 1),
            _ => return false,
        };
    }

    i == bytes.len()
}

/// Tokens that stay quoted because a model could confuse them with a literal,
/// a number, standalone punctuation, or a non-finite float spelling.
///
/// Pure-ASCII tokens (the common case) never fold outside ASCII, so the whole
/// check runs over bytes without the `to_lowercase` allocation.
pub(crate) fn is_reserved_lon_token(token: &str) -> bool {
    let bytes = token.as_bytes();
    if bytes.iter().all(u8::is_ascii) {
        is_reserved_ascii_bytes(bytes)
    } else {
        let folded = token.to_lowercase();
        AMBIGUOUS_LITERALS.contains(&folded.as_str())
            || is_non_finite_like(&folded)
            || is_numeric_like(bytes)
    }
}

#[inline]
pub(crate) fn is_reserved_ascii_bytes(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    if is_ambiguous_ascii_literal(bytes) {
        return true;
    }
    match bytes[0] {
        b'0'..=b'9' => is_numeric_like(bytes),
        b'+' | b'-' | b'.' => is_non_finite_ascii(bytes) || is_numeric_like(bytes),
        b'n' | b'N' | b'i' | b'I' => is_non_finite_ascii(bytes),
        _ => false,
    }
}

#[inline]
fn is_ambiguous_ascii_literal(bytes: &[u8]) -> bool {
    match bytes.len() {
        1 => matches!(bytes[0], b'n' | b'N' | b'y' | b'Y' | b'~' | b'.'),
        2 => bytes.eq_ignore_ascii_case(b"no") || bytes.eq_ignore_ascii_case(b"on"),
        3 => {
            bytes.eq_ignore_ascii_case(b"nil")
                || bytes.eq_ignore_ascii_case(b"yes")
                || bytes.eq_ignore_ascii_case(b"off")
        }
        4 => {
            bytes.eq_ignore_ascii_case(b"null")
                || bytes.eq_ignore_ascii_case(b"none")
                || bytes.eq_ignore_ascii_case(b"true")
        }
        5 => bytes.eq_ignore_ascii_case(b"false"),
        9 => bytes.eq_ignore_ascii_case(b"undefined"),
        _ => false,
    }
}

fn is_non_finite_ascii(bytes: &[u8]) -> bool {
    let mut body = bytes;
    if matches!(body.first(), Some(b'+') | Some(b'-')) {
        body = &body[1..];
    }
    if body.first() == Some(&b'.') {
        body = &body[1..];
    }
    match body.len() {
        3 => body.eq_ignore_ascii_case(b"nan") || body.eq_ignore_ascii_case(b"inf"),
        8 => body.eq_ignore_ascii_case(b"infinity"),
        _ => false,
    }
}

const AMBIGUOUS_LITERALS: [&str; 14] = [
    "null",
    "true",
    "false",
    "undefined",
    "none",
    "nil",
    "yes",
    "no",
    "on",
    "off",
    "y",
    "n",
    "~",
    ".",
];

fn is_non_finite_like(folded: &str) -> bool {
    let unsigned = folded
        .strip_prefix('+')
        .or_else(|| folded.strip_prefix('-'))
        .unwrap_or(folded);
    let bare = unsigned.strip_prefix('.').unwrap_or(unsigned);
    matches!(bare, "nan" | "inf" | "infinity")
}

fn is_numeric_like(bytes: &[u8]) -> bool {
    let body = match bytes.first() {
        Some(b'+') | Some(b'-') => &bytes[1..],
        _ => bytes,
    };
    decimal_like(body).is_some_and(|end| end == body.len())
        || is_underscore_fraction(body)
        || is_radix_like(body)
}

/// Matches `[0-9]+(?:_[0-9]+)*(?:\.[0-9_]*)?(?:[eE][+-]?[0-9_]*)?` and returns
/// the matched length.
fn decimal_like(body: &[u8]) -> Option<usize> {
    let mut i = digit_run(body, 0)?;
    while body.get(i) == Some(&b'_') {
        i = digit_run(body, i + 1)?;
    }
    if body.get(i) == Some(&b'.') {
        i = digit_or_underscore_run(body, i + 1);
    }
    if matches!(body.get(i), Some(&b'e') | Some(&b'E')) {
        i += 1;
        if matches!(body.get(i), Some(&b'+') | Some(&b'-')) {
            i += 1;
        }
        i = digit_or_underscore_run(body, i);
    }
    Some(i)
}

/// Matches `\.[0-9_]+`.
fn is_underscore_fraction(body: &[u8]) -> bool {
    body.first() == Some(&b'.')
        && body.len() > 1
        && body[1..].iter().all(|&d| d.is_ascii_digit() || d == b'_')
}

/// Matches `0[xX][0-9a-fA-F_]+`, `0[bB][01_]+`, and `0[oO][0-7_]+`.
fn is_radix_like(body: &[u8]) -> bool {
    if body.len() < 3 || body[0] != b'0' {
        return false;
    }
    let rest = &body[2..];
    match body[1] {
        b'x' | b'X' => rest.iter().all(|&d| d.is_ascii_hexdigit() || d == b'_'),
        b'b' | b'B' => rest.iter().all(|&d| matches!(d, b'0' | b'1' | b'_')),
        b'o' | b'O' => rest.iter().all(|&d| matches!(d, b'0'..=b'7' | b'_')),
        _ => false,
    }
}

fn digits_end(bytes: &[u8], mut i: usize) -> usize {
    while matches!(bytes.get(i), Some(&d) if d.is_ascii_digit()) {
        i += 1;
    }
    i
}

fn digit_run(bytes: &[u8], start: usize) -> Option<usize> {
    let end = digits_end(bytes, start);
    (end > start).then_some(end)
}

fn digit_or_underscore_run(bytes: &[u8], mut i: usize) -> usize {
    while matches!(bytes.get(i), Some(d) if d.is_ascii_digit() || *d == b'_') {
        i += 1;
    }
    i
}

/// Whether a bare token read from LON source text may stay unquoted as a
/// string value (internal colons allowed; edge colons and reserved tokens excluded).
pub(crate) fn can_use_bare_lon_string(token: &str) -> bool {
    bare_eligible_token(token, true) && !is_reserved_lon_token(token)
}

/// Whether a bare token read from LON source text may stay unquoted as an
/// object key or schema field name. Reserved spellings are allowed because the
/// key context fixes the value type, while colons are forbidden everywhere.
pub(crate) fn can_use_bare_lon_key(token: &str) -> bool {
    bare_eligible_token(token, false)
}

fn bare_eligible_token(token: &str, allow_internal_colon: bool) -> bool {
    let bytes = token.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let last = bytes.len() - 1;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte < 0x80 {
            if is_ascii_bare_forbidden(byte)
                || (byte == b'\'' && (index == 0 || index == last))
                || (byte == b':' && (!allow_internal_colon || index == 0 || index == last))
            {
                return false;
            }
            index += 1;
            continue;
        }
        let c = token[index..]
            .chars()
            .next()
            .expect("index is on a UTF-8 boundary");
        let code = c as u32;
        if is_lon_whitespace(code) || requires_visibility_escape(code) {
            return false;
        }
        index += c.len_utf8();
    }
    true
}

pub(crate) fn bare_eligible_units(units: &[u16], allow_internal_colon: bool) -> bool {
    if units.is_empty() {
        return false;
    }
    let last = units.len() - 1;
    let mut index = 0;
    while index < units.len() {
        let unit = units[index];
        if unit < 0x80 {
            let byte = unit as u8;
            if is_ascii_bare_forbidden(byte)
                || (byte == b'\'' && (index == 0 || index == last))
                || (byte == b':' && (!allow_internal_colon || index == 0 || index == last))
            {
                return false;
            }
            index += 1;
            continue;
        }
        let code = u32::from(unit);
        if is_lon_whitespace(code) || requires_visibility_escape(code) {
            return false;
        }
        if (0xD800..=0xDBFF).contains(&unit) {
            let Some(&low) = units.get(index + 1) else {
                return false;
            };
            if !(0xDC00..=0xDFFF).contains(&low) {
                return false;
            }
            let rune = surrogate_pair_rune(unit, low);
            if requires_visibility_escape(rune) {
                return false;
            }
            index += 2;
            continue;
        }
        if (0xDC00..=0xDFFF).contains(&unit) {
            return false;
        }
        index += 1;
    }
    true
}

pub(crate) fn surrogate_pair_rune(high: u16, low: u16) -> u32 {
    0x10000 + ((u32::from(high) - 0xD800) << 10) + u32::from(low) - 0xDC00
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_number_tokens() {
        for token in ["0", "-0", "1", "1.5", "-12.5e+2", "1e+02", "1E-3", "10"] {
            assert!(is_json_number_token(token), "{token}");
        }
        for token in [
            "01", ".5", "1.", "1e", "1e+", "-", "+1", "0x10", "1_000", "", "nan", "1 2",
        ] {
            assert!(!is_json_number_token(token), "{token}");
        }
    }

    #[test]
    fn reserved_lon_tokens() {
        for token in [
            "null",
            "NULL",
            "true",
            "False",
            "undefined",
            "None",
            "nil",
            "yes",
            "NO",
            "on",
            "Off",
            "y",
            "N",
            "~",
            ".",
            "NaN",
            "nan",
            "+Infinity",
            "-inf",
            ".NaN",
            "+.inf",
            "01",
            "+1",
            ".5",
            "1.",
            "1e",
            "1e+",
            "0x10",
            "0b101",
            "0o77",
            "1_000",
            "._",
        ] {
            assert!(is_reserved_lon_token(token), "{token}");
        }
        for token in [
            "table",
            "2026-08-02",
            "123abc",
            "Ada",
            "e",
            "..",
            "-",
            "1-2",
            "0x",
            "Infinityx",
            "1_",
        ] {
            assert!(!is_reserved_lon_token(token), "{token}");
        }
    }

    #[test]
    fn bare_eligibility() {
        for token in [
            "Ada",
            "don't",
            "O'Reilly",
            "users",
            "简体",
            "0",
            "null",
            "e\u{301}",
            "a|b",
            "https://lon.dev/docs",
            "2026-08-02T12:30:00Z",
        ] {
            assert!(bare_eligible_token(token, true), "{token:?}");
        }
        assert!(bare_eligible_token("a|b", false));
        assert!(!bare_eligible_token("a:b", false));
        for token in [
            "",
            "'quoted'",
            "users'",
            ":8080",
            "foo:",
            ":",
            "a b",
            "a;b",
            "a,b",
            "a(b",
            "a)b",
            "a[b",
            "a{b",
            "a\"b",
            "a\\b",
            "a\u{2028}b",
            "a\u{0}b",
            "a\u{ad}b",
        ] {
            assert!(!bare_eligible_token(token, true), "{token:?}");
        }
    }
}
