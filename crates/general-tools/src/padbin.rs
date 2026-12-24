// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2002 Damian Yerrick

//! Pads a file with `0xFF` to a multiple of a size.

use std::io::{self, Read, Write};

/// No cartridge or flash chip is larger, a bigger request is a typo that would fill the disk.
pub const LIMIT: u64 = 1 << 32;

/// Bytes to add to a file of `length` bytes. `factor` must not be zero.
pub fn missing(length: u64, factor: u64) -> u64 {
    match length % factor {
        0 => 0,
        over => factor - over,
    }
}

pub fn pad(out: &mut impl Write, count: u64) -> io::Result<()> {
    io::copy(&mut io::repeat(0xFF).take(count), out).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(missing(0, 256), 0);
        assert_eq!(missing(1, 256), 255);
        assert_eq!(missing(512, 256), 0);
        assert_eq!(missing(5, u64::MAX), u64::MAX - 5);
        let mut out = Vec::new();
        pad(&mut out, 3000).unwrap();
        assert_eq!(out, vec![0xFF; 3000]);
    }
}
