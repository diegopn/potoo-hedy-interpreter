
Official CI and release builds target Linux x86_64 and Windows x86_64. macOS is no longer supported. Any macOS archives or instructions below refer to historical releases only.
<p align="center">
  <img src="https://diegopn.github.io/potoo-site/src/assets/images/language-interpreter-icon.svg?v=1c651ca7" alt="Potoo IDE language interpreter icon" width="120" />
</p>

<h1 align="center">Hedy Interpreter</h1>

<p align="center">A host-driven Rust interpreter for the English Hedy language profile, levels 1–16.</p>

<p align="center">
  <a href="https://github.com/diegopn/potoo-hedy-interpreter/releases">Download</a> ·
  <a href="https://diegopn.github.io/potoo-site/manual/hedy/">Website</a> ·
  <a href="https://diegopn.github.io/potoo-site/manual/hedy/">User manual</a>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white"></a>
  <a href="https://doc.rust-lang.org/cargo/"><img alt="Cargo" src="https://img.shields.io/badge/Cargo-DEA584?style=for-the-badge&logo=rust&logoColor=white"></a>
  <img alt="Rust library" src="https://img.shields.io/badge/Rust_library-4A86CF?style=for-the-badge">
  <img alt="CLI" src="https://img.shields.io/badge/CLI-6A4C93?style=for-the-badge">
</p>

Practice English Hedy programs from levels 1–16 through a standalone interpreter.

**Key features**

- Follow each level’s documented syntax, from print and ask to functions and while loops.
- Use variables, stored answers, lists, random selection, and list iteration.
- Write conditionals, repeat blocks, functions, and Python-style expressions.
- Run console input/output, sleep, and random selection in the CLI.
- Connect turtle, audio, and keyboard operations through an embedding host.


This Rust package is part of the Potoo IDE ecosystem and is separate from the desktop interface. Compatibility with the IDE has not been implemented or verified.

Hedy is a textual, gradual, multilingual programming language. This crate implements the English syntax profile described by the current Hedy teacher manual and English level grammars. It does not include official translations of command words for other locales.

## Original language references

- [Official Hedy teacher manual](https://www.hedy.org/for-teachers/manual)
- [Official English level grammars](https://github.com/hedyorg/hedy/tree/main/grammars-Total)
- [Potoo Hedy manual](https://diegopn.github.io/potoo-site/manual/hedy/)

## Supported language features

- **Level 1:** `print`, `ask`, `answer`, `echo` with an optional prefix, turtle movement and turns, and `play`. Bare `forward` defaults to 50 steps; bare `turn` turns right.
- **Level 2:** variables with `is`, stored answers, and `sleep`.
- **Level 3:** lists, random selection, and adding or removing list items.
- **Level 4:** quoted text, turtle `clear`, and `color`.
- **Levels 5–6:** conditionals, `else`, `elif`, and list-membership conditions.
- **Level 7:** arithmetic expressions, decimal values, and `=` assignment.
- **Level 8:** one-line `repeat`; **levels 9–12** add indented blocks, nesting, boolean conditions, list iteration, and parameterless `define`/`call` functions.
- **Level 13:** Python-like expressions, `input()`, comparison operators, and colon-terminated conditionals. The earlier `ask` assignment form is rejected from this level onward.
- **Level 14:** bracketed list literals and indexing, Python-style list and `range` loops.
- **Level 15:** Python-style function definitions, calls, parameters, and return values.
- **Level 16:** `while` loops.
- Runtime values include text, numbers, booleans, and lists. Function locals, recursive calls, short-circuit boolean operators, random selection, and source-located diagnostics are supported.
- The host API supplies input/output, random selection, sleep, turtle drawing, audio, and keyboard state. A statement limit stops unbounded loops and recursion.

The library exposes an explicit level and a caller-supplied `Vocabulary`. Supplying translated command words does not provide a complete or verified localized Hedy profile.

## Host capabilities and limits

The command-line runner connects text input and output to standard input/output and supplies random selection and sleep. It has no graphical turtle, audio device, or keyboard event source; those commands return an explicit error unless an embedding host provides them. The crate interprets Hedy source and does not implement the upstream website, lessons, classroom features, or visual editor.

The parser also accepts `if key is pressed` as an optional host-backed extension. It is not counted as part of the documented level-1–16 language profile.

## Source example

Save a level-16 program in `example.hedy`:

```text
print("Hello, Hedy!")
```

## Development

Use Rust 1.93 or later for local development. Run these commands from the repository root:

```sh
cargo fmt --all -- --check
cargo check --locked
cargo test --locked --all-targets
```

## Standalone command-line runner

Choose its Hedy level when running it:

```sh
potoo-hedy --level 16 example.hedy
```

Use a level from 1 through 16. The CLI reports source diagnostics before execution and stops after the default statement limit. It connects text input/output, random selection, and sleep to the host; turtle drawing, audio playback, and keyboard events require an embedding host.

## Install a prebuilt runner

After a release is published, download `SHA256SUMS` and the archive for your platform from the [GitHub Releases page](https://github.com/diegopn/potoo-hedy-interpreter/releases). The archive names are:

- Linux x86_64 GNU: `potoo-hedy-interpreter-<tag>-x86_64-unknown-linux-gnu.tar.gz`
- Windows x86_64 MSVC: `potoo-hedy-interpreter-<tag>-x86_64-pc-windows-msvc.zip`
- Intel macOS: `potoo-hedy-interpreter-<tag>-x86_64-apple-darwin.tar.gz`
- Apple silicon macOS: `potoo-hedy-interpreter-<tag>-aarch64-apple-darwin.tar.gz`

Replace `<tag>` with the downloaded release tag and use the filename for your platform. The Linux build is made on Ubuntu 22.04 and may require a sufficiently recent glibc. On Linux or macOS, set `archive` to the exact downloaded filename and verify its matching checksum entry before extracting:

```sh
set -euo pipefail
archive="potoo-hedy-interpreter-<tag>-x86_64-unknown-linux-gnu.tar.gz"
matches="$(awk -v archive="$archive" '$2 == archive { count++; line = $0 } END { if (count != 1) exit 1; print line }' SHA256SUMS)"
if command -v sha256sum >/dev/null 2>&1; then
  printf '%s\n' "$matches" | sha256sum --check -
else
  printf '%s\n' "$matches" | shasum -a 256 --check -
fi
mkdir -p "$HOME/.local/bin"
tar -xzf "$archive"
install -m 0755 "${archive%.tar.gz}/potoo-hedy" "$HOME/.local/bin/potoo-hedy"
export PATH="$HOME/.local/bin:$PATH"
```

For Intel or Apple silicon macOS, use the corresponding archive name above. Add the `PATH` line to `~/.profile` or your shell configuration to keep it for future sessions. On Windows PowerShell, use the Windows archive and verify the exact entry before extraction:

```powershell
$archive = "potoo-hedy-interpreter-<tag>-x86_64-pc-windows-msvc.zip"
$checksumEntries = @(Get-Content .\SHA256SUMS | Where-Object { $_ -match "^\w+\s+$([regex]::Escape($archive))$" })
if ($checksumEntries.Count -ne 1) { throw "Expected one SHA256SUMS entry for $archive" }
$expected = ($checksumEntries[0] -split '\s+')[0].ToLowerInvariant()
$actual = (Get-FileHash -Algorithm SHA256 $archive).Hash.ToLowerInvariant()
if ($actual -ne $expected) { throw "SHA-256 mismatch for $archive" }
Expand-Archive -Path $archive -DestinationPath .
$bundleDir = [IO.Path]::GetFileNameWithoutExtension($archive)
$installDir = Join-Path $env:LOCALAPPDATA "Programs\potoo-hedy"
New-Item -ItemType Directory -Force $installDir | Out-Null
Copy-Item (Join-Path $bundleDir "potoo-hedy.exe") $installDir
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (($userPath -split ';') -notcontains $installDir) {
  $updatedPath = if ([string]::IsNullOrWhiteSpace($userPath)) { $installDir } else { "$userPath;$installDir" }
  [Environment]::SetEnvironmentVariable("Path", $updatedPath, "User")
}
$env:Path = "$installDir;$env:Path"
```

The Windows commands add the user-writable install directory to your user `PATH`; open a new terminal to use the command in future sessions.

## Install from source

Install Rust 1.93 or later, then build and install the CLI from this repository:

```sh
cargo build --release --locked --bin potoo-hedy
cargo install --path . --locked --bin potoo-hedy
```

Cargo installs the command in its configured binary directory, usually `~/.cargo/bin`. Ensure that directory is on `PATH`, then run `potoo-hedy --level 16 example.hedy`.

## Use as a Rust library

Add the crate as a Git dependency in your application's `Cargo.toml`:

```toml
[dependencies]
potoo-hedy-interpreter = { git = "https://github.com/diegopn/potoo-hedy-interpreter.git", branch = "main" }
```

Call `parse(source, level, vocabulary)` to create a program, then pass it to `Interpreter::new(host).run(&program)`. Select the Hedy level explicitly and use `Vocabulary::english()` for English command words. Implement `Host` to provide input and output; commands that need random selection, sleep, turtle drawing, audio, or keyboard input require the corresponding host methods.

## License

This project is licensed under [GPL-3.0-or-later](LICENSE).

## Support

If this interpreter is useful in your work, you can support its continued development:

<p align="left">
  <a href="https://github.com/sponsors/diegopn"><img alt="Become a sponsor" src="https://img.shields.io/badge/Become_a_sponsor-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## Project policies

- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)

## DOI and citation

No Figshare DOI is assigned for this project. Use the repository's [main branch](https://github.com/diegopn/potoo-hedy-interpreter/tree/main) as the source.

Suggested reference (ABNT NBR 6023:2018):

> NASCIMENTO, Diego Pereira do. *Hedy Interpreter*. 2026. Programa de computador. Disponível em: https://github.com/diegopn/potoo-hedy-interpreter/tree/main. Acesso em: 3 dez. 2026.

The parser limits expression depth to 48 and block nesting to 16. Execution also limits combined expression and block depth to 48 and function calls to 16. Function bodies can read their own parameters and global variables. Caller-local variables are not visible. Larger inputs receive a diagnostic. Very small native stacks may still require process isolation.
