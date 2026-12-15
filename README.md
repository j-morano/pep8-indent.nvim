# pep8-indent.nvim

PEP8 compatible Python indentation for Neovim, written in Rust.

The rules live in a small native library without dependencies (`src/`), which
`lua/pep8_indent.lua` calls through LuaJIT's FFI.

## Installation

Needs a Rust toolchain. Have your plugin manager run `cargo build --release` in
the plugin directory after installing and updating, e.g. with lazy.nvim:

```lua
{ dir = "~/Programs/pep8-indent.nvim", build = "cargo build --release" }
```

Remove other Python indent plugins, as whichever comes first in 'runtimepath'
wins. If the library is missing or outdated, a warning is shown and Neovim's own
indent file is used. Restart Neovim after rebuilding.

## Configuration

The first two can also be set per buffer (`b:`).

- `g:pep8_indent_multiline_string` (default `0`): indent of new lines in
  multiline strings. `-1` keeps the existing indent; `-2` adds a level if the
  string was opened at the end of the previous line, and otherwise lines up with
  the opening parenthesis.
- `g:pep8_indent_hang_closing` (default `0`): set to `1` to line up
  closing brackets with the items instead of the opening line.
- `g:pep8_indent_library`: path of the library, if it is not in
  `target/release`.

## Tests

`cargo test` runs the unit tests, and `tests/spec.vim` in Neovim (`nvim` has to be
in `$PATH`).

## License

MIT, see `LICENSE`.

Based on [vim-python-pep8-indent](https://github.com/Vimjas/vim-python-pep8-indent)
by David Bustos, Eric Mc Sween, Hynek Schlawack, Daniel Hahler and contributors,
who released it to the public domain (CC0).
