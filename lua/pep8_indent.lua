-- Glue for the Rust library that does the actual work, see src/.

local ffi = require('ffi')

ffi.cdef([[
int pep8_indent(const char *text, size_t len, int lnum, int shiftwidth,
                int tabstop, int multiline_string, bool hang_closing);
]])

local lib

local function load()
  local name = ({ Windows = 'pep8_indent.dll', OSX = 'libpep8_indent.dylib' })[ffi.os]
    or 'libpep8_indent.so'
  local root = vim.fs.dirname(vim.fs.dirname(debug.getinfo(1, 'S').source:sub(2)))
  local path = vim.g.pep8_indent_library or vim.fs.joinpath(root, 'target', 'release', name)
  local ok, result = pcall(function()
    local loaded = ffi.load(path)
    -- Fails if the library is outdated.
    local _ = loaded.pep8_indent
    return loaded
  end)
  if not ok then
    error('pep8-indent: run "cargo build --release": ' .. result, 0)
  end
  return result
end

--- Buffer-local option, falling back to the global one.
local function option(name)
  local value = vim.b[name]
  if value == nil then
    value = vim.g[name]
  end
  return value
end

local M = {}

--- Indent for line `lnum` (default: v:lnum) of the current buffer, for 'indentexpr'.
function M.indent(lnum)
  lnum = lnum or vim.v.lnum
  -- The following line matters too.
  local text = table.concat(vim.api.nvim_buf_get_lines(0, 0, lnum + 1, false), '\n')
  local hang_closing = option('pep8_indent_hang_closing')
  return lib.pep8_indent(
    text,
    #text,
    lnum,
    vim.fn.shiftwidth(),
    vim.bo.tabstop,
    option('pep8_indent_multiline_string') or 0,
    hang_closing == true or (tonumber(hang_closing) or 0) ~= 0
  )
end

--- Sets up the current buffer. Raises an error if the library cannot be loaded.
function M.attach()
  lib = lib or load()
  vim.b.did_indent = true
  vim.bo.lisp = false
  vim.bo.autoindent = true
  vim.bo.indentexpr = "v:lua.require'pep8_indent'.indent()"
  vim.bo.indentkeys = '!^F,o,O,<:>,0),0],0},=elif,=except'
  vim.b.undo_indent = 'setlocal lisp< autoindent< indentexpr< indentkeys<'
end

return M
