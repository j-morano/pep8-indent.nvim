//! Runs `tests/spec.vim` in Neovim.

use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn spec() {
    // The library that was built along with this test, in the same directory.
    let exe = std::env::current_exe().unwrap();
    let library = exe.with_file_name(format!("{DLL_PREFIX}pep8_indent{DLL_SUFFIX}"));
    assert!(library.exists(), "{} not found", library.display());

    let output = Path::new(env!("CARGO_TARGET_TMPDIR")).join("spec.txt");
    let _ = std::fs::remove_file(&output);
    let status = Command::new("nvim")
        .args(["--headless", "-u", "NONE", "-i", "NONE", "-n", "--cmd"])
        .arg(format!(
            "let g:pep8_indent_library = '{}'",
            library.display()
        ))
        .args(["-S", "tests/spec.vim"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("SPEC_OUTPUT", &output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("cannot run nvim");
    let report = std::fs::read_to_string(&output).unwrap_or_default();
    assert!(status.success(), "{status}\n{report}");
}
