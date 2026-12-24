// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright Rafael Vuijk (Dark Fader)

//! Turns a BMP with 8 or 24 bits per pixel into raw pixel data.

use std::io::{self, Write};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// The pixel format of the output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// r5g5b5x1, the GP32 and the default.
    #[default]
    Gp32,
    /// r5g6b5, the GP2X.
    Gp2x,
    /// x1b5g5r5. The DS wants the top bit set.
    Bgr555 { opaque: bool },
    /// The red part, after [`Image::keep_indices`] the palette index.
    Index,
    /// b2g3r3.
    Bgr233,
    /// Three bytes, red first.
    Rgb888,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Planes,
    Compression,
    BitDepth,
    Size,
    Truncated,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Planes => "Unsupported number of planes!",
            Self::Compression => "Unsupported compression type!",
            Self::BitDepth => "Unsupported bit depth!",
            Self::Size => "Unsupported image size!",
            Self::Truncated => "The bitmap file is too short!",
        })
    }
}

impl std::error::Error for Error {}

#[derive(Debug)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub bits: u16,
    /// The color table of an 8 bit image.
    pub palette: Option<Box<[Rgb; 256]>>,
    /// Rows from the top, as the BMP stores them.
    pixels: Vec<u8>,
}

fn u32_at(data: &[u8], at: usize) -> Result<u32, Error> {
    let bytes = data.get(at..at + 4).ok_or(Error::Truncated)?;
    Ok(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
}

impl Image {
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        let header = data.get(..54).ok_or(Error::Truncated)?;
        if header[26..28] != [1, 0] {
            return Err(Error::Planes);
        }
        if u32_at(header, 30)? != 0 {
            return Err(Error::Compression);
        }
        let width = u32_at(header, 18)? as i32;
        let height = u32_at(header, 22)? as i32;
        // Top-down bitmaps make upstream fail, and no side has more than 32767 pixels in a sprite.
        if !(1..=0x7FFF).contains(&width) || !(1..=0x7FFF).contains(&height) {
            return Err(Error::Size);
        }
        let bits = u16::from_le_bytes([header[28], header[29]]);
        let (width, height) = (width as usize, height as usize);
        let line = match bits {
            8 => width,
            24 => width * 3,
            _ => return Err(Error::BitDepth),
        };
        let palette = if bits == 8 {
            let table = data.get(54..54 + 1024).ok_or(Error::Truncated)?;
            let mut palette = Box::new([Rgb::default(); 256]);
            for (color, quad) in palette.iter_mut().zip(table.as_chunks::<4>().0) {
                *color = Rgb {
                    b: quad[0],
                    g: quad[1],
                    r: quad[2],
                };
            }
            Some(palette)
        } else {
            None
        };
        let start = u32_at(header, 10)? as usize;
        let stride = line.next_multiple_of(4);
        let raster = data.get(start..).ok_or(Error::Truncated)?;
        // The padding of the last stored row may be missing.
        if raster.len() < stride * (height - 1) + line {
            return Err(Error::Truncated);
        }
        let mut pixels = Vec::with_capacity(line * height);
        for y in (0..height).rev() {
            pixels.extend_from_slice(&raster[y * stride..][..line]);
        }
        Ok(Self {
            width: width as u32,
            height: height as u32,
            bits,
            palette,
            pixels,
        })
    }

    fn pixel(&self, x: u32, y: u32) -> Rgb {
        let at = (y * self.width + x) as usize;
        match &self.palette {
            Some(palette) => palette[usize::from(self.pixels[at])],
            None => {
                let [b, g, r] = self.pixels[at * 3..][..3].try_into().expect("three bytes");
                Rgb { r, g, b }
            }
        }
    }

    /// Puts the palette index of an 8 bit image into the red part of its color, which is
    /// what [`Format::Index`] writes. A 24 bit image has no index and stays as it is.
    pub fn keep_indices(&mut self) {
        if let Some(palette) = &mut self.palette {
            for (index, color) in (0..=255).zip(palette.iter_mut()) {
                *color = Rgb {
                    r: index,
                    ..Rgb::default()
                };
            }
        }
    }
}

/// The nearest color of a palette, weighted by how well the eye sees each part.
pub fn nearest(palette: &[Rgb; 256], color: Rgb) -> u8 {
    let square = |a: u8, b: u8| u32::from(a.abs_diff(b)).pow(2);
    let distance = |other: &Rgb| {
        square(color.r, other.r) * 28 + square(color.g, other.g) * 91 + square(color.b, other.b) * 9
    };
    let found = (0..=255u8).min_by_key(|&i| distance(&palette[usize::from(i)]));
    found.expect("the palette is not empty")
}

#[derive(Debug, Default)]
pub struct Options {
    pub format: Format,
    /// Match every pixel against this palette, whatever `format` says.
    pub quantize: Option<Box<[Rgb; 256]>>,
    /// Turn 90 degrees clockwise.
    pub rotate: bool,
    /// The sprite header of the Mr.Mirko SDK.
    pub sprite_header: bool,
}

pub fn write(out: &mut impl Write, image: &Image, options: &Options) -> io::Result<()> {
    if options.sprite_header {
        out.write_all(b"Mr.M")?;
        out.write_all(&(image.width as u16).to_le_bytes())?;
        out.write_all(&(image.height as u16).to_le_bytes())?;
        out.write_all(&[0; 4])?;
    }
    let mut pixel = |x, y| -> io::Result<()> {
        let color = image.pixel(x, y);
        if let Some(palette) = &options.quantize {
            return out.write_all(&[nearest(palette, color)]);
        }
        let Rgb { r, g, b } = color;
        let (r5, g5, b5) = (u16::from(r >> 3), u16::from(g >> 3), u16::from(b >> 3));
        let word = match options.format {
            Format::Gp32 => b5 << 1 | g5 << 6 | r5 << 11,
            Format::Gp2x => b5 | u16::from(g & 0xFC) << 3 | u16::from(r & 0xF8) << 8,
            Format::Bgr555 { opaque } => b5 << 10 | g5 << 5 | r5 | u16::from(opaque) << 15,
            Format::Index => return out.write_all(&[r]),
            Format::Bgr233 => return out.write_all(&[b >> 6 << 6 | g >> 5 << 3 | r >> 5]),
            Format::Rgb888 => return out.write_all(&[r, g, b]),
        };
        out.write_all(&word.to_le_bytes())
    };
    if options.rotate {
        for x in 0..image.width {
            for y in (0..image.height).rev() {
                pixel(x, y)?;
            }
        }
    } else {
        for y in 0..image.height {
            for x in 0..image.width {
                pixel(x, y)?;
            }
        }
    }
    Ok(())
}

/// A palette file of 256 colors, three or four bytes each, red first.
pub fn parse_palette(data: &[u8]) -> Option<Box<[Rgb; 256]>> {
    let size = match data.len() {
        0x300 => 3,
        0x400 => 4,
        _ => return None,
    };
    let mut palette = Box::new([Rgb::default(); 256]);
    for (color, entry) in palette.iter_mut().zip(data.chunks_exact(size)) {
        *color = Rgb {
            r: entry[0],
            g: entry[1],
            b: entry[2],
        };
    }
    Some(palette)
}

/// The color table as C numbers, 16 in a line, in the GP32 format.
pub fn write_palette_text(out: &mut impl Write, palette: &[Rgb; 256]) -> io::Result<()> {
    for (index, color) in palette.iter().enumerate() {
        let word = u16::from(color.b >> 3) << 1
            | u16::from(color.g >> 3) << 6
            | u16::from(color.r >> 3) << 11;
        let end = if index % 16 == 15 { '\n' } else { ',' };
        write!(out, "0x{word:04x}{end}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bmp(width: i32, height: i32, raster: &[u8]) -> Vec<u8> {
        let mut data = vec![0; 54];
        data[..2].copy_from_slice(b"BM");
        data[10..14].copy_from_slice(&54u32.to_le_bytes());
        data[18..22].copy_from_slice(&width.to_le_bytes());
        data[22..26].copy_from_slice(&height.to_le_bytes());
        data[26] = 1;
        data[28] = 24;
        data.extend_from_slice(raster);
        data
    }

    fn convert(image: &Image, options: &Options) -> Vec<u8> {
        let mut out = Vec::new();
        write(&mut out, image, options).unwrap();
        out
    }

    #[test]
    fn rows_are_flipped_and_rotated() {
        // Bottom row blue and green, top row red and white.
        let raster = [255, 0, 0, 0, 255, 0, 0, 0, 0, 0, 255, 255, 255, 255];
        let image = Image::parse(&bmp(2, 2, &raster)).unwrap();
        let options = Options {
            format: Format::Rgb888,
            ..Options::default()
        };
        assert_eq!(
            convert(&image, &options),
            [255, 0, 0, 255, 255, 255, 0, 0, 255, 0, 255, 0]
        );
        let options = Options {
            format: Format::Bgr555 { opaque: true },
            rotate: true,
            ..Options::default()
        };
        assert_eq!(
            convert(&image, &options),
            [0, 0xFC, 0x1F, 0x80, 0xE0, 0x83, 0xFF, 0xFF]
        );
    }

    #[test]
    fn indices() {
        let mut data = bmp(2, 1, &[]);
        data[28] = 8;
        data.resize(54 + 1024, 0x55);
        data[10..14].copy_from_slice(&(54u32 + 1024).to_le_bytes());
        data.extend_from_slice(&[200, 3]);
        let mut image = Image::parse(&data).unwrap();
        image.keep_indices();
        let options = Options {
            format: Format::Index,
            ..Options::default()
        };
        assert_eq!(convert(&image, &options), [200, 3]);
    }

    #[test]
    fn broken_files() {
        let parse = |data: &[u8]| Image::parse(data).unwrap_err();
        assert_eq!(parse(b"BM"), Error::Truncated);
        assert_eq!(parse(&bmp(2, -2, &[])), Error::Size);
        assert_eq!(parse(&bmp(0x7FFF, 0x7FFF, &[0; 16])), Error::Truncated);
    }

    #[test]
    fn palette_search_keeps_the_first_of_equals() {
        let mut palette = [Rgb::default(); 256];
        palette[7] = Rgb { r: 9, g: 9, b: 9 };
        palette[8] = palette[7];
        assert_eq!(nearest(&palette, Rgb { r: 8, g: 9, b: 9 }), 7);
    }
}
