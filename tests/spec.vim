" Checks the indent while typing. Run through tests/neovim.rs, or:
"   nvim -u NONE -i NONE -n --headless -S tests/spec.vim
" Failures are written to $SPEC_OUTPUT (default: stdout).

let &runtimepath = expand('<sfile>:p:h:h') . ',' . $VIMRUNTIME
set noswapfile
filetype plugin indent on

let s:failures = []
let s:checks = 0
let s:context = ''
let s:test = ''

let s:proposed = {lnum -> v:lua.require'pep8_indent'.indent(lnum)}

function! Check(what, expected) abort
    let s:checks += 1
    if a:what ==# 'indent'
        let actual = indent('.')
    elseif a:what ==# 'proposed'
        let pos = getpos('.')
        let actual = s:proposed(line('.'))
        call setpos('.', pos)
    else
        let actual = eval(a:what)
    endif
    if actual !=# a:expected
        call add(s:failures, printf('%s%s: %s: expected %s, got %s',
                    \ s:context, s:test, a:what, string(a:expected), string(actual)))
    endif
endfunction

" Check the indent / proposed indent / any expression while typing.
function! I(expected) abort
    return "\<Cmd>call Check('indent', " . a:expected . ")\<CR>"
endfunction
function! P(expected) abort
    return "\<Cmd>call Check('proposed', " . a:expected . ")\<CR>"
endfunction

function! T(name, ...) abort
    let s:test = a:name
    silent %delete _
    " The first line is a corner case, so start on the third.
    call feedkeys("i\<CR>\<CR>\<Esc>" . join(a:000, ''), 'xt')
endfunction

" Like T(), but starting in the first line.
function! T1(name, ...) abort
    let s:test = a:name
    silent %delete _
    call feedkeys(join(a:000, ''), 'xt')
endfunction

function! s:common(sw, hang) abort
    let s:context = printf('sw=%d hang=%d: ', a:sw, a:hang)
    let &l:shiftwidth = a:sw
    let &l:tabstop = a:sw
    let &l:softtabstop = a:sw
    setlocal expandtab
    let g:pep8_indent_hang_closing = a:hang
    let sw = a:sw
    let closing = a:hang ? sw : 0

    call T('first line', '0ggipass', I(0), P(0), "\<Esc>==", I(0))
    call T('after (', "itest(\<CR>", P(sw), 'something', I(sw), "\<Esc>==", I(sw))
    call T('closing )', "itest(\<CR>)", I(closing))
    call T('( followed by something', "itest(something,\<CR>", I(5), "more,\<CR>", I(5))
    call T('( followed by something, closing', "itest(something,\<CR>)", I(5))
    call T('closing ) indented further', "itest(something,\<CR>  )", I(7))
    call T('{ and comment', "imydict = {  # comment\<CR>", I(sw), "1: 1,\<CR>", I(sw))
    call T('{ and comment, closing', "imydict = {  # comment\<CR>}", I(closing))
    call T('gq', 'itest(something_very_long_blaaaaaaaaa, "some_very_long_string_blaaaaaaaaaaaaaaaaaaaa"',
                \ "\<Esc>gqq", I(5))
    call T('multiple brackets', "if({\<CR>", I(sw))
    call T('multiple brackets, last', "ifff({123: 456,\<CR>", I(5))
    call T('# in string before colon', "iif \"some#thing\" == \"test\":#test\<CR>pass", I(sw))
    call T('# before colon', "iif \"some#thing\" == \"test\"#:test\<CR>", I(0))
    call T('unfinished string', "i\"test:\<CR>", P(-1), I(0))
    call T('unfinished string: no dedent', "iif True:\<CR>\"test:\<Esc>", P(sw), I(sw))
    call T('colon in string', "itest(\":\".join([\"1\",\"2\"]))\<CR>if True:", I(0), P(0))
    call T('slice', "ib = a[2:]\<CR>", I(0), P(0))
    call T('empty line in block', "idef a():\<CR>1\<CR>\<CR>2\<Esc>kcc", I(sw))
    call T('empty line before non-empty', "idef a():\<CR>1\<CR>\<CR>\<CR>2\<Esc><<kcc", I(0))
    call T('empty line before non-empty, nested',
                \ "idef a():\<CR>1\<CR>\<CR>\<CR>\<Esc>0i\<Tab>2\<Esc>kcc", I(sw))
    call T('empty line after multi-line', "idef a():\<CR>x = (1 +\<CR>2)\<CR>\<CR>y\<Esc>kcc", I(sw))
    call T('empty line after stop', "iif x:\<CR>if y:\<CR>pass\<CR>\<CR>z\<Esc>kcc", I(sw))
    call T('while', "iwhile True:\<CR>pass", I(sw))
    call T('def, closing on same line', "idef long_function_name(\<CR>arg", I(sw), '):', I(sw * 2))
    call T('def, closing on new line', "idef long_function_name(\<CR>arg", I(sw), "\<CR>", I(sw),
                \ ')', I(closing * 2), ':', I(closing * 2), "\<Esc>k", I(sw))
    call T('class', "iclass Foo(\<CR>", I(sw))
    call T('for-else', "ifor x in \"abc\":\<CR>pass\<CR>else:", I(0))
    call T('if-else in for', "ifor x in \"abc\":\<CR>if True:\<CR>pass\<CR>else:", I(sw))

    let ambiguous = sw == 4 ? 8 : 4
    call T('if (', "iif (111 and\<CR>", I(ambiguous), "222):\<CR>", I(sw), "pass\<CR>", I(0))
    call T('while (', "iwhile (111 and\<CR>", I(7), "222):\<CR>", I(sw), "pass\<CR>", I(0))
    call T('E127', "i[\<CR>x for x in foo\<CR>if (\<CR>", I(sw * 2))
    call T('multiple parens', "iif (111 and (222 and 333\<CR>", I(13), "and 444\<CR>", I(13),
                \ ")\<CR>", I(ambiguous), "and 555):\<CR>", I(sw), "pass\<CR>", I(0))

    call T('backslash', "ivalue = test + \\\<CR>", I(sw))
    call T('backslash, control', "iif somevalue == xyz and \\\<CR>", I(sw * 2))
    call T('backslash, relative', "i\<Tab>value = test + \\\<CR>", I(sw * 2))

    let dedented = "i\<Tab>\<Tab>if x:\<CR>y = True\<CR>\<Esc>"
    call T('dedented 1', dedented, "0i\<Tab>if y:", P(-1))
    call T('dedented 2', dedented, "0i\<Tab>\<Tab>if y:", P(-1))
    call T('dedented, invalid', dedented, "i    while True:\<CR>",
                \ "\<Cmd>call Check('indent(\".\") - indent(line(\".\") - 1)', " . sw . ")\<CR>")
    call T('dedented from non-empty', "i\<Tab>\<Tab>if x:\<CR>y = True\<CR>\<CR>\<Esc>",
                \ "0i\<Tab>if y:", P(-1))

    for [first, second] in [['if x', 'elif y'], ['if x', 'else'], ['for x in y', 'else'],
                \ ['else', 'finally'], ['try', 'except'], ['try', 'else'], ['try', 'finally'],
                \ ['except', 'else'], ['except', 'except'], ['except', 'finally']]
        call T(first . '-' . second, "i\<Tab>\<Tab>" . first . ":\<CR>" . second . ':', I(sw * 2))
    endfor

    let try = "iif x:\<CR>try:\<CR>pass\<CR>except:\<CR>pass\<CR>"
    call T('try in if', try, I(sw), 'else:', I(sw), P(sw))
    call T('try in if, dedented', try, "else:\<Esc><<", I(0), P(0))
    call T('else in nested if', "iif foo:\<CR>if bar:\<CR>pass\<CR>else:", I(sw))
    call T('else outside of nested if', "iif True:\<CR>if True:\<CR>pass\<CR>\<Esc>0",
                \ I(0), P(sw), 'ielse:', I(0), P(0))
endfunction

function! s:multiline(value) abort
    setlocal sw=4 ts=4 sts=4 et
    let g:pep8_indent_hang_closing = 0
    unlet! g:pep8_indent_multiline_string
    if a:value isnot# ''
        let g:pep8_indent_multiline_string = a:value
    endif
    let s:context = 'multiline_string=' . a:value . ': '
    let value = a:value is# '' ? 0 : a:value

    " Proposed and resulting indent.
    let E = {prev, default -> value == -2 ? P(default) . I(default)
                \ : P(value) . I(value == -1 ? prev : value)}

    call T('in call', "itest(\"\"\"\<CR>", E(0, 4))
    call T('in call, with contents', "itest(\"\"\"second line\<CR>", E(0, 5))
    call T('assigned', "itest = \"\"\"\<CR>", E(0, 4))
    call T('assigned, indented', "i    test = \"\"\"\<CR>", E(4, 8))
    call T('finished', "i    test = \"\"\<CR>", I(4))
    call T('finished, new one', "i    test = \"\"\<CR>\"\"", I(4))
    call T('docstring', "i    \"\"\"\<CR>", I(4), P(4))
    call T('docstring, closing', "i    \"\"\"\<CR>\<CR>\"\"\"", I(4), P(4))
    call Check('getline(3)', '    """')
    call T('docstring, other quotes', "i    \"\"\"\<CR>\<Esc>0C'''", I(0), P(-1))
    call T('docstring with contents', "i    \"\"\"First line\<CR>", I(4), P(4))

    " Breaking a string after the opening parenthesis.
    let indent = value == -2 ? 8 : value == -1 ? 4 : value
    call T('break string', "i    foo(\"\"\"bar\<Left>\<Left>\<Left>\<CR>", I(indent), P(-1),
                \ "\<CR>", I(indent), "\<End>\<CR>", I(indent), "\<CR>", I(indent))
endfunction

function! s:far_away(open, counts) abort
    call T1('far away ' . a:open, a:open . "\<CR>", P(4))
    for lines in a:counts
        call T1(printf('far away %s: %d', a:open, lines), a:open, "\<Esc>",
                    \ "\<Cmd>call append('$', repeat([''], " . (lines - 1) . "))\<CR>Go", I(4))
    endfor
endfunction

function! s:misc() abort
    let s:context = ''
    setlocal sw=4 ts=4 sts=4 et
    unlet! g:pep8_indent_multiline_string
    let g:pep8_indent_hang_closing = 0

    call s:far_away('ifrom foo import (', [10, 50])
    call s:far_away('ibar = [', [10, 100])
    call s:far_away('ijson = {', [10, 1000])

    call T1('compact dict', "id = {\"one\": 1,\<CR>", P(5), '"two": 2}', P(5), "\<CR>", P(0))
    call T1('using O', "iif foo:\<CR>1\<CR>\<CR>", I(4), "\<Esc>ko", I(4), "\<Esc>kO", I(4),
                \ "\<Esc>i2\<Esc>O", I(4), "\<Esc>j\<Esc>O", I(0))
    call T1('parens in string', "iif foo.startswith(\"(\"):\<CR>", I(4))
    call T1('TODO', "iif 1:  # TODO\<Esc>o", I(4))
    let nested = "if 1:\<CR>if 2:\<CR>pass\<CR>else:\<CR>pass\<CR>elif 3:\<Esc>"
    call T1('elif after else', 'i' . nested, I(0))
    call T1('elif after else, indented', 'i    ' . nested, I(4))
    call T1('elif after two ifs', "iif 1:\<CR>if 2:\<CR>pass\<CR>elif 3:\<CR>pass\<CR>", I(4),
                \ "\<Esc>", I(0), P(4), 'ielif 4:', I(0), P(0), "\<CR>", I(4), P(4))
    call T('bytes', "ireg = b\"[\"\<Esc>o", I(0))
    call T('adjacent strings', "ifoo(\"a\"\<CR>\<Esc>0C\"b\"", P(4))
    call T('with, backslash', "iwith foo, \\\<Esc>o", I(8))
    call T('tabs', "\<Cmd>setlocal noet sw=8 ts=8 sts=0\<CR>iif x:\<CR>foo(\<CR>", I(16),
                \ "\<Cmd>setlocal sw=4 ts=4 sts=4 et\<CR>")
endfunction

function! s:run() abort
    " Fail right away if the library cannot be loaded.
    lua require('pep8_indent').attach()
    bwipe!
    set filetype=python
    call Check('&indentexpr', "v:lua.require'pep8_indent'.indent()")
    call Check('&indentkeys =~# "=elif"', 1)
    call Check('&autoindent', 1)
    for sw in [4, 3]
        for hang in [0, 1]
            call s:common(sw, hang)
        endfor
    endfor
    for value in ['', 0, -1, -2]
        call s:multiline(value)
    endfor
    call s:misc()

    new
    set filetype=cython
    setlocal sw=4 ts=4 sts=4 et
    let s:context = 'cython: '
    call T('cdef', "icdef long_function_name(\<CR>arg", I(4))
    call T('cpdef', "icpdef long_function_name(\<CR>arg", I(4))
    call T('cdef, ambiguous', "icdef foo(\<CR>arg):", I(8))
endfunction

try
    call s:run()
catch
    call add(s:failures, v:throwpoint . ': ' . v:exception)
endtry
call writefile(s:failures + [printf('%d checks, %d failures', s:checks, len(s:failures))],
            \ empty($SPEC_OUTPUT) ? '/dev/stdout' : $SPEC_OUTPUT)
if empty(s:failures)
    qall!
else
    cquit
endif
