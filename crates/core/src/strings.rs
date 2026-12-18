//! T40: the pure value helpers of the port's runtime that have no Rust twin yet: `runtime._py_concat`, `_py_copy`, `long_to_digits`
//! and `str_of_long` (the Pascal `Str(value:width, s)` of 23E4:12F6, without its guest-memory shell). Strings are Pascal strings:
//! a length byte, then the characters. Each function follows the oracle's Python line by line, including what Python's slices do
//! with an index below zero or past the end; `probe_strings` in `probe.rs` compares them with the oracle on 500 cases a row.

use crate::mem::M16;

/// Python's `s[:end]` on a byte string: a negative `end` counts from the right, an `end` past the length is the length.
fn head(s: &[u8], end: i64) -> &[u8] {
    let len = s.len() as i64;
    let end = if end < 0 { (len + end).max(0) } else { end.min(len) };
    &s[..end as usize]
}

/// Python's `s[start:stop]` for a start and stop that are not negative.
fn between(s: &[u8], start: usize, stop: usize) -> &[u8] {
    let stop = stop.min(s.len());
    let start = start.min(stop);
    &s[start..stop]
}

fn s16(v: u32) -> i64 {
    (v as u16 as i16) as i64
}

/// `runtime.long_to_digits` (23E4:11E4): a signed 32-bit value as ASCII digits, `-` first when negative.
pub fn long_to_digits(value: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut value = value;
    if value & 0x8000_0000 != 0 {
        value = value.wrapping_neg();
        out.push(b'-');
    }
    out.extend_from_slice(value.to_string().as_bytes());
    out
}

/// `runtime._py_concat` (06B7): `b` appended to `a`, the length saturating at 255.
pub fn py_concat(a: &[u8], b: &[u8]) -> Vec<u8> {
    let total = a[0] as u32 + b[0] as u32;
    if total > 0xFF {
        let mut out = vec![0xFF];
        out.extend_from_slice(&a[1..]);
        out.extend_from_slice(between(b, 1, 1 + 0xFF - a[0] as usize));
        out
    } else {
        let mut out = vec![total as u8];
        out.extend_from_slice(&a[1..]);
        out.extend_from_slice(&b[1..]);
        out
    }
}

/// `runtime._py_copy` (0676): `Copy(s, index, count)`: the index raised to 1 when it is not above 0, the count to 0 when negative (both
/// signed), no characters when the index is past the length.
pub fn py_copy(s: &[u8], index: u32, count: u32) -> Vec<u8> {
    let mut ax = s[0] as i64;
    let mut cx = (index & M16) as i64;
    if s16(cx as u32) <= 0 {
        cx = 1;
    }
    if ax < cx {
        return vec![0];
    }
    ax = ax - cx + 1;
    let mut count = (count & M16) as i64;
    if s16(count as u32) < 0 {
        count = 0;
    }
    if ax > count {
        ax = count;
    }
    let mut out = vec![ax as u8];
    out.extend_from_slice(between(s, cx as usize, (cx + ax) as usize));
    out
}

/// `runtime.str_of_long` (23E4:12F6): the digits of `value`, clipped to `maxlen`, padded on the left to `width`. Returns the Pascal bytes
/// and the pad count. `width` and `maxlen` are read as signed words, and a negative `maxlen` makes Python's slice count from the right.
pub fn str_of_long(value: u32, width: u32, maxlen: u32) -> (Vec<u8>, u32) {
    let digits = long_to_digits(value);
    let mut cx = digits.len() as i64;
    let mut ax = s16(width & M16);
    let dx = s16(maxlen & M16);
    if ax > dx {
        ax = dx;
    }
    if cx > dx {
        cx = dx;
    }
    if ax < cx {
        ax = cx;
    }
    let pad = ax - cx;
    let mut out = vec![(ax & 0xFF) as u8];
    out.extend(std::iter::repeat(b' ').take(pad.max(0) as usize));
    out.extend_from_slice(head(&digits, cx));
    (out, pad as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pascal(text: &[u8]) -> Vec<u8> {
        let mut v = vec![text.len() as u8];
        v.extend_from_slice(text);
        v
    }

    #[test]
    fn digits_of_a_negative_long_start_with_a_minus() {
        assert_eq!(long_to_digits(0), b"0");
        assert_eq!(long_to_digits(1234), b"1234");
        assert_eq!(long_to_digits(0xFFFF_FFFF), b"-1");
        assert_eq!(long_to_digits(0x8000_0000), b"-2147483648");
    }

    #[test]
    fn concat_saturates_at_255_and_keeps_the_first_string_whole() {
        assert_eq!(py_concat(&pascal(b"ab"), &pascal(b"cde")), pascal(b"abcde"));
        let a = pascal(&[b'x'; 200]);
        let b = pascal(&[b'y'; 100]);
        let c = py_concat(&a, &b);
        assert_eq!(c[0], 0xFF);
        assert_eq!(c.len(), 256);
        assert_eq!(&c[201..], &[b'y'; 55][..]);
    }

    #[test]
    fn copy_raises_a_low_index_to_one_and_a_negative_count_to_zero() {
        let s = pascal(b"abcdef");
        assert_eq!(py_copy(&s, 2, 3), pascal(b"bcd"));
        assert_eq!(py_copy(&s, 0, 2), pascal(b"ab"));
        assert_eq!(py_copy(&s, 0xFFFF, 2), pascal(b"ab"));
        assert_eq!(py_copy(&s, 2, 0xFFFF), pascal(b""));
        assert_eq!(py_copy(&s, 7, 2), vec![0]);
        assert_eq!(py_copy(&s, 5, 9), pascal(b"ef"));
    }

    #[test]
    fn str_of_long_pads_to_the_width_and_clips_to_the_maximum() {
        assert_eq!(str_of_long(42, 5, 255), (pascal(b"   42"), 3));
        assert_eq!(str_of_long(12345, 2, 255), (pascal(b"12345"), 0));
        assert_eq!(str_of_long(12345, 9, 3), (pascal(b"123"), 0));
        assert_eq!(str_of_long(7, 0, 255), (pascal(b"7"), 0));
    }

    #[test]
    fn a_negative_maximum_clips_from_the_right_as_python_slices_do() {
        // maxlen -1: ax = min(width, -1) = -1 and cx = -1, so the length byte is 0xFF, the pad 0, and digits[:-1] drops the last character
        // (the oracle's own result for these arguments is (b"\xff12", 0))
        let (out, pad) = str_of_long(123, 0, 0xFFFF);
        assert_eq!(pad, 0);
        assert_eq!(out, b"\xff12");
    }
}
