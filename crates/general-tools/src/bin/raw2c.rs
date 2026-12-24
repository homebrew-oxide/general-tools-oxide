// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright Dave (WinterMute) Murphy

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

use general_tools::raw2c::{self, Names};

fn create(
    path: &str,
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    write(&mut out)?;
    out.flush()
}

fn convert(names: &Names) -> Result<(), String> {
    let context = |path: &str, error: io::Error| format!("raw2c: {path}: {error}");
    if names.array.is_empty() {
        return Err(format!("raw2c: {}: no file name to use", names.source));
    }
    // Read everything first, the source file can be one of the two outputs.
    let data = fs::read(&names.source).map_err(|e| context(&names.source, e))?;
    let source = format!("{}.c", names.array);
    let header = format!("{}.h", names.array);
    create(&source, |out| raw2c::write_source(out, names.array, &data))
        .map_err(|e| context(&source, e))?;
    create(&header, |out| raw2c::write_header(out, names.array)).map_err(|e| context(&header, e))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    eprintln!("Raw2C by WinterMute");
    if args.is_empty() {
        eprintln!(
            "Usage:\traw2c filename<ext>\n\
             \tConverts a binary file to C array and header\n\
             \tdefault input extension is .bin"
        );
        return ExitCode::from(255);
    }
    let mut file = None;
    for argument in &args {
        match argument.as_bytes() {
            // Upstream accepts these two and does nothing with them.
            [b'-', b'h' | b's', ..] => {}
            [b'-', ..] => println!("Unknown option: {argument}"),
            _ => file = Some(argument),
        }
    }
    let result = match file {
        Some(argument) => convert(&raw2c::names(argument)),
        None => Err("raw2c: no input file".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
