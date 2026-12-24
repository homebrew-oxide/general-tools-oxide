// SPDX-License-Identifier: GPL-3.0-or-later

//! The `strtoul` of C with base 0, which the tools read their numbers with.

/// Reads as far as the digits go. Overflow saturates and a `-` negates, as in C.
pub fn strtoul(text: &[u8]) -> u64 {
    let text = text.trim_ascii_start();
    let (negative, text) = match text.first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let (radix, text) = match text {
        [b'0', b'x' | b'X', rest @ ..] => (16, rest),
        [b'0', ..] => (8, text),
        _ => (10, text),
    };
    let value = text
        .iter()
        .map_while(|&b| (b as char).to_digit(radix))
        .fold(0u64, |sum, digit| {
            sum.saturating_mul(radix.into())
                .saturating_add(digit.into())
        });
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes() {
        assert_eq!(strtoul(b"256"), 256);
        assert_eq!(strtoul(b"0400"), 256);
        assert_eq!(strtoul(b" 0x100z"), 256);
        assert_eq!(strtoul(b"-1"), u64::MAX);
        assert_eq!(strtoul(b""), 0);
    }
}
