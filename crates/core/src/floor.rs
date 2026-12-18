//! T36: Python's integer division and the x86 `idiv` the port modules use on data. Rust's `/` and `%` truncate toward zero;
//! Python's `//` and `%` floor, so they differ for a negative operand. Every `//` and `%` of the routines translated so far
//! is on an unsigned word (a register, a byte, a masked remainder), where the two agree; these helpers exist for the first
//! routine that divides a negative number, and are tested here, not yet used by a routine.

/// Python `a // b` (b != 0): the quotient rounded toward minus infinity.
pub fn floor_div(a: i64, b: i64) -> i64 {
    let q = a / b;
    if a % b != 0 && ((a < 0) != (b < 0)) { q - 1 } else { q }
}

/// Python `a % b` (b != 0): the remainder has the sign of the divisor.
pub fn floor_mod(a: i64, b: i64) -> i64 {
    a - b * floor_div(a, b)
}

/// `attributes.idiv(a, b)`: x86 `idiv` of the signed word `a` by `b`: (quotient, remainder), truncated toward zero, each
/// masked to a word (the remainder keeps the dividend's sign before the mask).
pub fn idiv(a: i64, b: i64) -> (u32, u32) {
    let mut q = a.abs() / b.abs();
    if (a < 0) != (b < 0) {
        q = -q;
    }
    ((q & 0xFFFF) as u32, ((a - q * b) & 0xFFFF) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rust's own operators truncate: these are the values Python's `//` and `%` do not give.
    #[test]
    fn floor_differs_from_truncation_for_negative_operands() {
        assert_eq!((-3i64) / 2, -1);
        assert_eq!(floor_div(-3, 2), -2);
        assert_eq!((-3i64) % 2, -1);
        assert_eq!(floor_mod(-3, 2), 1);
        assert_eq!(floor_div(3, -2), -2);
        assert_eq!(floor_mod(3, -2), -1);
        assert_eq!(floor_div(-4, 2), -2);
        assert_eq!(floor_mod(-4, 2), 0);
        assert_eq!(floor_div(7, 2), 3);
        assert_eq!(floor_mod(7, 2), 1);
    }

    /// `idiv` truncates, and a negative remainder comes out as the word's two's complement.
    #[test]
    fn idiv_truncates_and_masks() {
        assert_eq!(idiv(-7, 8), (0, 0xFFF9)); // -7 = 0 * 8 + -7
        assert_eq!(idiv(-17, 8), (0xFFFE, 0xFFFF)); // -2 * 8 + -1
        assert_eq!(idiv(17, 8), (2, 1));
        assert_eq!(idiv(17, -8), (0xFFFE, 1));
        assert_eq!(idiv(0, 8), (0, 0));
    }
}
