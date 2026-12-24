// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2002 Damian Yerrick

use std::fs::OpenOptions;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::ExitCode;

use general_tools::{number, padbin};

fn run(factor: u64, path: &Path) -> Result<(), String> {
    let context = |error: io::Error| format!("could not open {}: {error}", path.display());
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(context)?;
    let length = file.seek(SeekFrom::End(0)).map_err(context)?;
    let count = padbin::missing(length, factor);
    if count > padbin::LIMIT {
        return Err(format!("error: padding would add {count} bytes"));
    }
    let mut out = BufWriter::new(file);
    padbin::pad(&mut out, count)
        .and_then(|()| out.flush())
        .map_err(|error| format!("could not write {}: {error}", path.display()))
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [factor, path] = args.as_slice() else {
        eprintln!(
            "pads a binary file to an integer multiple of a given number of bytes\n\
             syntax: padbin FACTOR FILE\n\
             FACTOR can be decimal (e.g. 256), octal (e.g. 0400), or hex (e.g. 0x100)"
        );
        return ExitCode::FAILURE;
    };
    let factor = number::strtoul(factor.as_encoded_bytes());
    let result = if factor < 2 {
        Err("error: FACTOR must be greater than or equal to 2".to_owned())
    } else {
        run(factor, Path::new(path))
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
