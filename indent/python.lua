if vim.b.did_indent then
  return
end

local ok, err = pcall(require('pep8_indent').attach)
if not ok then
  -- b:did_indent is still unset, so Neovim's own indent file gets used.
  vim.notify_once(err, vim.log.levels.WARN)
end
