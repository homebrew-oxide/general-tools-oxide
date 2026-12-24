// SPDX-License-Identifier: MIT
// Copyright 2003 - 2005 Damian Yerrick
// Copyright 2004 - 2017 Dave (WinterMute) Murphy

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use general_tools::bin2s::{self, Options};

struct Arguments {
    options: Options,
    header: Option<PathBuf>,
    files: Vec<PathBuf>,
    help: bool,
}

fn usage(program: &str) {
    eprint!(
        "general-tools 1.4.4\n\
         {program} - convert binary files to assembly language\n\
         usage: {program} [option ...] [binary files ...]\n\
         Options:\n\
         \x20 -h, --help        show this help\n\
         \x20 -a, --alignment   set parameter for .align\n\
         \x20     --apple-llvm  output for apple assembler\n\
         \x20 -H, --header      output C header\n"
    );
}

/// `strtoul` with base 0, cut to the `int` that the alignment is printed from.
fn number(text: &[u8]) -> i32 {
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
    (if negative {
        value.wrapping_neg()
    } else {
        value
    }) as i32
}

fn parse(args: Vec<OsString>) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        options: Options {
            alignment: 4,
            apple_llvm: false,
            header: false,
        },
        header: None,
        files: Vec::new(),
        help: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let bytes = arg.as_encoded_bytes();
        if bytes == b"--" {
            parsed.files.extend(args.by_ref().map(PathBuf::from));
        } else if let Some(long) = bytes.strip_prefix(b"--") {
            let mut parts = long.splitn(2, |&b| b == b'=');
            let name = parts.next().unwrap_or_default();
            let attached = parts.next().map(|v| v.to_vec());
            let is = |full: &str| !name.is_empty() && full.as_bytes().starts_with(name);
            let mut value = || {
                attached
                    .clone()
                    .or_else(|| args.next().map(OsString::into_encoded_bytes))
                    .ok_or_else(|| {
                        format!("option '--{}' requires an argument", name.escape_ascii())
                    })
            };
            if name == b"a" || name == b"h" {
                return Err(format!("option '--{}' is ambiguous", name.escape_ascii()));
            } else if is("apple-llvm") {
                parsed.options.apple_llvm = true;
            } else if is("header") {
                parsed.header = Some(path_from(value()?)?);
            } else if is("alignment") {
                parsed.options.alignment = number(&value()?);
            } else if is("help") {
                parsed.help = true;
                return Ok(parsed);
            } else {
                return Err(format!("unrecognized option '--{}'", name.escape_ascii()));
            }
        } else if let [b'-', letter, rest @ ..] = bytes {
            // Every letter either ends the parsing or takes the rest of the word.
            match letter {
                b'h' => {
                    parsed.help = true;
                    return Ok(parsed);
                }
                b'a' | b'H' => {
                    let value = if rest.is_empty() {
                        args.next()
                            .map(OsString::into_encoded_bytes)
                            .ok_or_else(|| {
                                format!("Option -{} requires an argument.", *letter as char)
                            })?
                    } else {
                        rest.to_vec()
                    };
                    if *letter == b'a' {
                        parsed.options.alignment = number(&value);
                    } else {
                        parsed.header = Some(path_from(value)?);
                    }
                }
                other => return Err(format!("Unknown option `-{}'.", other.escape_ascii())),
            }
        } else {
            parsed.files.push(arg.into());
        }
    }
    parsed.options.header = parsed.header.is_some();
    Ok(parsed)
}

fn path_from(bytes: Vec<u8>) -> Result<PathBuf, String> {
    String::from_utf8(bytes)
        .map(PathBuf::from)
        .map_err(|_| "the header name is not valid UTF-8".to_owned())
}

fn run(arguments: Arguments) -> Result<(), String> {
    let context = |what: &str, error: io::Error| format!("bin2s: {what}: {error}");
    let mut header = match &arguments.header {
        Some(path) => {
            let what = format!("could not create {}", path.display());
            let mut file = BufWriter::new(File::create(path).map_err(|e| context(&what, e))?);
            bin2s::write_header_prologue(&mut file).map_err(|e| context(&what, e))?;
            Some(file)
        }
        None => None,
    };

    let mut out = BufWriter::new(io::stdout().lock());
    for path in &arguments.files {
        let what = format!("could not open {}", path.display());
        let file = File::open(path).map_err(|e| context(&what, e))?;
        let metadata = file.metadata().map_err(|e| context(&what, e))?;
        if metadata.is_dir() {
            return Err(format!("bin2s: {what}: it is a directory"));
        }
        let length = metadata.len();
        if length == 0 {
            eprintln!("bin2s: warning: skipping empty file {}", path.display());
            continue;
        }
        let name = bin2s::base_name(path.as_os_str().as_encoded_bytes());
        bin2s::write_module(
            &mut out,
            name,
            &mut BufReader::new(file),
            length,
            arguments.options,
        )
        .map_err(|e| context(&path.display().to_string(), e))?;
        if let Some(header) = &mut header {
            bin2s::write_declarations(header, name, length).map_err(|e| context("header", e))?;
        }
    }
    out.flush().map_err(|e| context("output", e))?;
    if let Some(header) = &mut header {
        header.flush().map_err(|e| context("header", e))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut args = std::env::args_os();
    let program = args
        .next()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let args: Vec<_> = args.collect();
    if args.is_empty() {
        usage(&program);
        return ExitCode::from(255);
    }
    let result = parse(args).and_then(|arguments| {
        if arguments.help {
            usage(&program);
            Ok(())
        } else {
            run(arguments)
        }
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
