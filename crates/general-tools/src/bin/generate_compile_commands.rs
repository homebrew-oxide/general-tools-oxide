// SPDX-License-Identifier: GPL-3.0-or-later

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use general_tools::compile_commands;

const PART: &str = "compile_commands.part";

/// Builds run this program in parallel. The shell script of upstream locks the same file.
fn lock() -> io::Result<File> {
    let directory = if cfg!(unix) {
        PathBuf::from("/tmp")
    } else {
        env::temp_dir()
    };
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join("compile_commands.lock"))?;
    file.lock()?;
    Ok(file)
}

fn is_program(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    metadata.is_file()
}

/// The `which` of the shell.
fn which(name: &str) -> Option<String> {
    if name.contains('/') {
        return is_program(Path::new(name)).then(|| name.to_owned());
    }
    env::split_paths(&env::var_os("PATH")?)
        .map(|directory| directory.join(name))
        .find(|path| is_program(path))
        .map(|path| path.to_string_lossy().into_owned())
}

/// `pwd` of a shell keeps the symbolic links that led here.
fn working_directory() -> io::Result<PathBuf> {
    let real = env::current_dir()?;
    let shell = env::var_os("PWD")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && fs::canonicalize(path).is_ok_and(|path| path == real));
    Ok(shell.unwrap_or(real))
}

fn run(args: &[String]) -> io::Result<bool> {
    let _lock = lock()?;
    match args.first().map(String::as_str) {
        Some("end") => {
            let mut part = OpenOptions::new().append(true).create(true).open(PART)?;
            part.write_all(b"]\n")?;
            fs::rename(PART, "compile_commands.json")?;
        }
        Some("add") => {
            let argument = |index: usize| args.get(index).map_or("", String::as_str);
            // `ccache gcc` is two programs, both get their full path.
            let command: Vec<String> = argument(1).split_whitespace().filter_map(which).collect();
            let entry = compile_commands::entry(
                !Path::new(PART).is_file(),
                &working_directory()?.to_string_lossy(),
                &command.join(" "),
                argument(2),
                argument(3),
            );
            let mut part = OpenOptions::new().append(true).create(true).open(PART)?;
            part.write_all(entry.as_bytes())?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            println!("Usage: add command arguments file\n       end");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("generate_compile_commands: {error}");
            ExitCode::FAILURE
        }
    }
}
