// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright Rafael Vuijk (Dark Fader)

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

use general_tools::bmp2bin::{self, Format, Image, Options, Rgb};

const USAGE: &str = "bmp2bin 1.08

Syntax: bmp2bin [-flags] <input.bmp> <output.raw> [<palette.txt>]

Flags/parameters:
  -i                  8 bits output, LUT, GP32 256 colors palette
  -e                  8 bits output, b2g3r3)
  -1 palette.act      8 bits output, palette quantization method 1
  -g                  16 bits output, x1b5g5r5, GameBoy
  -d                  16 bits output, x1b5g5r5, DS, x bit set
  -p                  16 bits output, r5g5b5x1, GP32 (default)
  -q                  16 bits output, r5g6b5, GP2X
  -t                  24 bits output, b8g8r8
  -r                  rotate 90 degrees clockwise
  -x                  write sprite header, Mr.Mirko SDK
";

#[derive(Default)]
struct Arguments {
    flags: Vec<u8>,
    palette: Option<OsString>,
    files: Vec<OsString>,
}

impl Arguments {
    fn parse(args: impl Iterator<Item = OsString>) -> Self {
        let mut parsed = Self::default();
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            match arg.as_encoded_bytes() {
                [b'-', letters @ ..] => {
                    for &letter in letters {
                        parsed.flags.push(letter);
                        // Every digit takes the next argument as the palette file. Upstream
                        // goes on to read the rest of that name as flags.
                        if letter.is_ascii_digit() {
                            parsed.palette = args.next();
                        }
                    }
                }
                _ if parsed.files.len() < 3 => parsed.files.push(arg),
                _ => eprintln!("Error: Too many filenames given!"),
            }
        }
        parsed
    }

    fn has(&self, flag: u8) -> bool {
        self.flags.contains(&flag)
    }

    fn format(&self) -> Format {
        if self.has(b't') {
            Format::Rgb888
        } else if self.has(b'e') {
            Format::Bgr233
        } else if self.has(b'i') {
            Format::Index
        } else if self.has(b'g') || self.has(b'd') {
            Format::Bgr555 {
                opaque: self.has(b'd'),
            }
        } else if self.has(b'q') {
            Format::Gp2x
        } else {
            Format::Gp32
        }
    }
}

fn run(args: &Arguments, input: &Path, output: &Path) -> Result<(), String> {
    let mut quantize = None;
    if let Some(path) = &args.palette {
        let data = fs::read(path).map_err(|e| format!("Error opening palette file! {e}"))?;
        quantize = Some(bmp2bin::parse_palette(&data).ok_or("Unknown palette format!")?);
    }
    let data = fs::read(input).map_err(|e| format!("Error opening bitmap file! {e}"))?;
    let mut image = Image::parse(&data).map_err(|e| e.to_string())?;
    eprintln!("  The BMP is a {}bits image..", image.bits);

    if let Some(path) = args.files.get(2).filter(|_| args.has(b'i')) {
        let context = |e: io::Error| format!("Error opening output palette file! {e}");
        let mut out = BufWriter::new(File::create(path).map_err(context)?);
        if let Some(palette) = &image.palette {
            bmp2bin::write_palette_text(&mut out, palette).map_err(context)?;
        }
        out.flush().map_err(context)?;
    }

    if args.has(b'i') {
        image.keep_indices();
    }

    let options = Options {
        format: args.format(),
        // `-1` without a file matches against an all black palette, as upstream does.
        quantize: args
            .has(b'1')
            .then(|| quantize.unwrap_or_else(|| Box::new([Rgb::default(); 256]))),
        rotate: args.has(b'r'),
        sprite_header: args.has(b'x'),
    };
    if options.sprite_header {
        if options.rotate {
            println!("Please dont rotate Sprite...");
        }
        eprintln!("X: {}\nY: {}", image.width, image.height);
    }
    let context = |e: io::Error| format!("Error opening output file! {e}");
    let mut out = BufWriter::new(File::create(output).map_err(context)?);
    bmp2bin::write(&mut out, &image, &options)
        .and_then(|()| out.flush())
        .map_err(context)
}

fn main() -> ExitCode {
    let args = Arguments::parse(std::env::args_os().skip(1));
    let files = match args.files.as_slice() {
        [input, output, ..] if !args.has(b'?') && !args.has(b'h') => (input, output),
        _ => {
            eprint!("{USAGE}");
            return ExitCode::from(255);
        }
    };
    match run(&args, Path::new(files.0), Path::new(files.1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(255)
        }
    }
}
