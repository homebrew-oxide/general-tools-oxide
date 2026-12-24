# general-tools-oxide

[![Sponsor](https://img.shields.io/badge/Sponsor-DevYukine-EA4AAA?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/DevYukine)

general-tools-oxide is the set of small file tools for homebrew builds, a Rust rewrite of [general-tools](https://github.com/devkitPro/general-tools).

[Tools](#tools) · [Install](#install) · [Quick start](#quick-start) · [Differences](#differences-from-general-tools)

## Tools

| Program | What it does |
|---|---|
| `bin2s` | Turns binary files into an assembler module and a C header |
| `raw2c` | Turns a binary file into a C array and its header |
| `padbin` | Pads a file with `0xFF` to a multiple of a size |
| `bmp2bin` | Turns a BMP with 8 or 24 bits per pixel into raw pixel data |
| `generate_compile_commands` | Collects the compiler calls of a build in `compile_commands.json` |

Names, arguments and output files are those of general-tools 1.4.4, so build scripts that call them keep working.

## Install

You need [rustup](https://rustup.rs/). It reads `rust-toolchain.toml` and installs the toolchain that the project names.

```sh
# the programs, into ~/.cargo/bin
cargo install --locked --git https://github.com/homebrew-oxide/general-tools-oxide general-tools
```

If devkitPro is installed, put `~/.cargo/bin` before `/opt/devkitpro/tools/bin` in `PATH`.

## Quick start

```sh
# Assembler module on standard output, declarations in data.h
bin2s -H data.h data.bin > data.s

# data.c and data.h in the current folder
raw2c data.bin

# Grow game.gba to a multiple of 256 bytes
padbin 256 game.gba

# DS bitmap with 16 bits per pixel
bmp2bin -d picture.bmp picture.raw
```

## Options

| Option | Use it to |
|---|---|
| `bin2s -a N`, `--alignment N` | Align the data to `N` bytes (default 4) |
| `bin2s -H FILE`, `--header FILE` | Write C declarations to `FILE` |
| `bin2s --apple-llvm` | Write for the assembler of Apple |

`bmp2bin -h` lists the pixel formats and other flags of `bmp2bin`.

`generate_compile_commands add <compiler> <arguments> <file>` adds one entry, and `generate_compile_commands end` writes `compile_commands.json`.

## Differences from general-tools

The output is the same for the same input, except where general-tools writes a broken file or crashes:

| Program | Here |
|---|---|
| `bin2s` | `--alignment` takes a value |
| `raw2c` | A dot in a folder name, as in `../data`, is not taken for the extension |
| `raw2c` | Characters that C does not allow in names become `_` |
| `padbin` | A factor that would add more than 4 GiB is refused |
| `bmp2bin` | The name of a palette file is not read as flags |
| `bmp2bin` | Short, top-down and oversized bitmaps end with an error |
| `generate_compile_commands` | Backslashes are escaped, so the JSON stays valid |

`generate_compile_commands` does not convert MSYS paths to Windows paths.

The tools are tested on macOS. Their output is compared with that of general-tools.

## Development

```sh
cargo test
```

The tests run on your computer and need nothing else.

## Built with

- **Rust**, only the standard library.

## Contributing

Issues are welcome, and so are changes with a test. Run `cargo test` first. Commit subjects follow [Conventional Commits](https://www.conventionalcommits.org/).

## License

[GPL-3.0-or-later](LICENSE). `bin2s` is under the MIT license and `padbin` under GPL-2.0-or-later, as their source files say. [NOTICE](NOTICE) names the upstream version.

## Acknowledgments

The tools come from [general-tools](https://github.com/devkitPro/general-tools) by Damian Yerrick, Dave Murphy (WinterMute), Rafael Vuijk (Dark Fader) and devkitPro.
