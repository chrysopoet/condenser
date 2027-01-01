//! Byte-oriented, branchless/SWAR scanning primitives for zero-dependency `poet-filter`.
//!
//! Every helper operates on UTF-8 byte slices with safe Rust only and preserves exact Unicode
//! semantics: ASCII bytes (`< 0x80`) never appear inside multi-byte UTF-8 sequences, so byte-level
//! delimiter searches, ECMA-48 escape skipping, and UTF-8 scalar counting always land on valid
//! character boundaries and match `str::chars()` identically.

use std::borrow::Cow;

const LO_BITS: u64 = 0x0101_0101_0101_0101;
const HI_BITS: u64 = 0x8080_8080_8080_8080;

/// Returns the index of the first occurrence of `needle` in `bytes`, using 8-byte SWAR zero-byte
/// detection before a scalar tail.
#[inline]
pub(crate) fn find_byte(bytes: &[u8], needle: u8) -> Option<usize> {
    let splat = u64::from(needle) * LO_BITS;
    let mut offset = 0;
    let (chunks, remainder) = bytes.as_chunks::<8>();
    for chunk in chunks {
        let word = u64::from_ne_bytes(*chunk);
        let xored = word ^ splat;
        let match_mask = xored.wrapping_sub(LO_BITS) & !xored & HI_BITS;
        if match_mask != 0 {
            #[cfg(target_endian = "little")]
            let lane = (match_mask.trailing_zeros() >> 3) as usize;
            #[cfg(target_endian = "big")]
            let lane = (match_mask.leading_zeros() >> 3) as usize;
            return Some(offset + lane);
        }
        offset += 8;
    }
    for (idx, &byte) in remainder.iter().enumerate() {
        if byte == needle {
            return Some(offset + idx);
        }
    }
    None
}

/// Counts Unicode scalar values in a valid UTF-8 string without decoding code points.
///
/// Every UTF-8 scalar begins with a leading byte `(b as i8) >= -64` (`(b & 0xC0) != 0x80`).
/// Accumulating in 16-byte `u8` lanes lets LLVM auto-vectorize the inner reduction into NEON/SSE
/// vector comparisons and horizontal adds while keeping short lines branch-free.
#[inline]
pub(crate) fn count_utf8_chars(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut total = 0usize;
    let (chunks, remainder) = bytes.as_chunks::<16>();
    for chunk in chunks {
        let mut lane_count = 0u8;
        for &byte in chunk {
            lane_count += u8::from((byte as i8) >= -64);
        }
        total += usize::from(lane_count);
    }
    for &byte in remainder {
        total += usize::from((byte as i8) >= -64);
    }
    total
}

/// Whether `text` contains only whitespace characters (matching `text.trim().is_empty()` exactly,
/// including non-ASCII Unicode `White_Space`, while taking a fast byte path for ASCII lines).
#[inline]
pub(crate) fn is_blank(text: &str) -> bool {
    for &byte in text.as_bytes() {
        if byte >= 0x80 {
            return text.trim().is_empty();
        }
        if !matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
            return false;
        }
    }
    true
}

/// Whether `text` is a non-empty run of ASCII decimal digits.
#[inline]
pub(crate) fn is_ascii_digits(text: &str) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit)
}

/// Whether `text` is a non-empty run of ASCII hexadecimal digits.
#[inline]
pub(crate) fn is_ascii_hexdigits(text: &str) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty() && bytes.iter().all(u8::is_ascii_hexdigit)
}

/// Removes ECMA-48 terminal escape sequences from `text`, borrowing `text` directly when no ESC
/// (`0x1b`) byte is present and copying clean runs as contiguous byte slices when escapes appear.
///
/// Matches the exact grammar of CSI (`ESC [`), command/control strings (`ESC ]`, `P`, `X`, `^`,
/// `_` ending at BEL or `ESC \`, cancelled and kept on CAN/SUB), intermediate escapes (`ESC` +
/// `0x20..=0x2f` + `0x30..=0x7e`), short escapes (`ESC` + `0x30..=0x7e`), and bare ESC bytes.
#[inline]
pub(crate) fn strip_escape_codes_cow(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    let Some(first_esc) = find_byte(bytes, 0x1b) else {
        return Cow::Borrowed(text);
    };
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..first_esc]);
    let mut pos = first_esc;
    let len = bytes.len();

    while pos < len {
        // `pos` currently points at `0x1b`. Consume it and inspect the next byte.
        pos += 1;
        if pos < len {
            match bytes[pos] {
                b'[' => {
                    pos += 1;
                    while pos < len && (0x30..=0x3f).contains(&bytes[pos]) {
                        pos += 1;
                    }
                    while pos < len && (0x20..=0x2f).contains(&bytes[pos]) {
                        pos += 1;
                    }
                    if pos < len && (0x40..=0x7e).contains(&bytes[pos]) {
                        pos += 1;
                    }
                }
                b']' | b'P' | b'X' | b'^' | b'_' => {
                    pos += 1;
                    while pos < len {
                        let b = bytes[pos];
                        if b == 0x18 || b == 0x1a {
                            // CAN and SUB cancel the control string and are kept.
                            break;
                        }
                        pos += 1;
                        if b == 0x07 {
                            break;
                        }
                        if b == 0x1b {
                            if pos < len && bytes[pos] == b'\\' {
                                pos += 1;
                            }
                            break;
                        }
                    }
                }
                0x20..=0x2f => {
                    pos += 1;
                    while pos < len && (0x20..=0x2f).contains(&bytes[pos]) {
                        pos += 1;
                    }
                    if pos < len && (0x30..=0x7e).contains(&bytes[pos]) {
                        pos += 1;
                    }
                }
                0x30..=0x7e => {
                    pos += 1;
                }
                _ => {}
            }
        }
        let run_start = pos;
        match find_byte(&bytes[run_start..], 0x1b) {
            Some(rel) => {
                let next_esc = run_start + rel;
                out.push_str(&text[run_start..next_esc]);
                pos = next_esc;
            }
            None => {
                out.push_str(&text[run_start..]);
                break;
            }
        }
    }
    Cow::Owned(out)
}
