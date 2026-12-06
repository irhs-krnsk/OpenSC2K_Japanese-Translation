//! Original Japanese text uses CP932 (Shift_JIS), with 0x5C escapes before
//! trail bytes that collide with grammar opcodes.

use super::sjis_table::ROWS;
use crate::bytes::{latin1, read_u32_be};
use std::collections::HashSet;
use std::sync::OnceLock;

const ARGUMENT_OPCODES: [u8; 8] = [0x25, 0x26, 0x2a, 0x3c, 0x40, 0x5b, 0x5c, 0x5e];
const LITERAL_OPCODE: u8 = 0x5c;
const MINIMUM_JAPANESE_CHARS: usize = 16;
const INVALID_PAIR: char = '\u{fffd}';
const FIRST_LEAD: usize = 0x80;
const TRAILS: usize = 256;

fn table() -> &'static [[u32; TRAILS]] {
    static TABLE: OnceLock<Vec<[u32; TRAILS]>> = OnceLock::new();

    TABLE.get_or_init(|| {
        let mut table = vec![[0; TRAILS]; TRAILS - FIRST_LEAD];

        for (lead, row) in ROWS {
            let points = &mut table[usize::from(lead) - FIRST_LEAD];

            for (trail, character) in row.chars().enumerate().take(TRAILS) {
                points[trail] = if character == INVALID_PAIR { 0 } else { u32::from(character) };
            }
        }

        table
    })
}

pub fn is_lead(b: u8) -> bool {
    (0x81..=0x9f).contains(&b) || (0xe0..=0xfc).contains(&b)
}

pub fn is_halfwidth_kana(b: u8) -> bool {
    (0xa1..=0xdf).contains(&b)
}

/// Half-width katakana (0xA1..=0xDF) to Unicode (U+FF61..=U+FF9F).
pub fn halfwidth_kana_point(b: u8) -> u32 {
    if is_halfwidth_kana(b) {
        0xff61 + u32::from(b - 0xa1)
    } else {
        0
    }
}

/// Plain CP932 (Shift_JIS) decoding without 0x5C grammar escapes (2 bytes per kanji/kana).
pub fn decode_at_plain(bytes: &[u8], at: usize) -> (u32, usize) {
    let Some(&lead) = bytes.get(at) else {
        return (0, 0);
    };

    if is_lead(lead) {
        let Some(&b2) = bytes.get(at + 1) else {
            return (0, 0);
        };

        let pt = table()[usize::from(lead) - FIRST_LEAD][usize::from(b2)];
        if pt > 0 {
            return (pt, 2);
        }

        return (0, 0);
    }

    let kana = halfwidth_kana_point(lead);
    if kana > 0 {
        return (kana, 1);
    }

    (0, 0)
}

/// Returns `(unicode_code_point, byte_length_consumed)` at `at`, or `(0, 0)` if invalid.
/// Handles both normal 2-byte pairs (len = 2) and 0x5C-escaped trail pairs (len = 3) in grammar.
pub fn decode_at(bytes: &[u8], at: usize) -> (u32, usize) {
    let Some(&lead) = bytes.get(at) else {
        return (0, 0);
    };

    if is_lead(lead) {
        let Some(&b2) = bytes.get(at + 1) else {
            return (0, 0);
        };

        if b2 == LITERAL_OPCODE {
            if let Some(&trail) = bytes.get(at + 2) {
                let pt = table()[usize::from(lead) - FIRST_LEAD][usize::from(trail)];
                if pt > 0 {
                    return (pt, 3);
                }
            }
        }

        let pt = table()[usize::from(lead) - FIRST_LEAD][usize::from(b2)];
        if pt > 0 {
            return (pt, 2);
        }

        return (0, 0);
    }

    let kana = halfwidth_kana_point(lead);
    if kana > 0 {
        return (kana, 1);
    }

    (0, 0)
}

fn is_japanese_point(point: u32) -> bool {
    (0x3040..=0x30ff).contains(&point)
        || (0x4e00..=0x9fff).contains(&point)
        || (0xff01..=0xff9f).contains(&point)
}

/// Detect plain Shift_JIS text resources (such as TEXT_JPN).
pub fn is_text(bytes: &[u8], record_boundaries: &[usize]) -> bool {
    let mut cursor = 0;
    let mut jp_chars = 0;

    for &end in record_boundaries.iter().chain([bytes.len()].iter()) {
        if end < cursor || end > bytes.len() {
            return false;
        }

        while cursor < end {
            let b = bytes[cursor];
            if b < 0x80 {
                cursor += 1;
                continue;
            }

            let (point, step) = decode_at_plain(bytes, cursor);
            if point == 0 || cursor + step > end {
                return false;
            }

            jp_chars += usize::from(is_japanese_point(point));
            cursor += step;
        }
    }

    jp_chars >= MINIMUM_JAPANESE_CHARS
}

/// Decode plain Shift_JIS text into UTF-8.
pub fn decode_text(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    let mut cursor = 0;

    while cursor < bytes.len() {
        let byte = bytes[cursor];

        if byte < 0x80 {
            text.push(char::from(byte));
            cursor += 1;
            continue;
        }

        let (point, step) = decode_at_plain(bytes, cursor);
        if point == 0 {
            return latin1(bytes);
        }

        let Some(character) = char::from_u32(point) else {
            return latin1(bytes);
        };

        text.push(character);
        cursor += step;
    }

    text
}

/// Whether newspaper grammar is Japanese Shift_JIS text.
pub fn is_grammar(grammar: &[u8], offsets: &[u8]) -> bool {
    let mut visited = HashSet::new();
    let mut jp_chars = 0;
    let mut invalid = 0;

    for at in (0..offsets.len().saturating_sub(3)).step_by(4) {
        let mut cursor = read_u32_be(offsets, at) as usize;
        if !visited.insert(cursor) {
            continue;
        }

        while cursor < grammar.len() && grammar[cursor] != 0 {
            let value = grammar[cursor];

            if is_lead(value) || is_halfwidth_kana(value) {
                let (point, step) = decode_at(grammar, cursor);
                if point > 0 {
                    jp_chars += usize::from(is_japanese_point(point));
                    cursor += step;
                    continue;
                }
                invalid += 1;
                cursor += 1;
                continue;
            }

            if ARGUMENT_OPCODES.contains(&value) {
                cursor += 2;
                continue;
            }

            if value >= 0x80 {
                invalid += 1;
            }

            cursor += 1;
        }
    }

    jp_chars >= MINIMUM_JAPANESE_CHARS && invalid == 0
}

/// Encode UTF-8 string into CP932 (Shift_JIS) bytes, stopping cleanly at a
/// character boundary so the output never exceeds `max_bytes`.
pub fn encode_text(text: &str, max_bytes: usize) -> Vec<u8> {
    use std::collections::HashMap;
    static REVERSE: OnceLock<HashMap<char, [u8; 2]>> = OnceLock::new();

    let rev = REVERSE.get_or_init(|| {
        let mut map = HashMap::new();
        for (lead, row) in ROWS {
            for (trail, ch) in row.chars().enumerate().take(TRAILS) {
                if ch != INVALID_PAIR {
                    map.entry(ch).or_insert([lead, trail as u8]);
                }
            }
        }
        map
    });

    let mut out = Vec::with_capacity(text.len().min(max_bytes));
    for ch in text.chars() {
        let code = ch as u32;
        if code < 0x80 {
            if out.len() + 1 > max_bytes {
                break;
            }
            out.push(code as u8);
        } else if (0xff61..=0xff9f).contains(&code) {
            if out.len() + 1 > max_bytes {
                break;
            }
            out.push((code - 0xff61 + 0xa1) as u8);
        } else if let Some(&pair) = rev.get(&ch) {
            if out.len() + 2 > max_bytes {
                break;
            }
            out.extend_from_slice(&pair);
        } else {
            if out.len() + 1 > max_bytes {
                break;
            }
            out.push(b'?');
        }
    }
    out
}
