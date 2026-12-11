//! The version the command prints is the version of the package that holds it.

use std::process::Command;

#[test]
fn the_command_prints_the_version_of_the_package_it_is_built_in() {
    let output = Command::new(env!("CARGO_BIN_EXE_whyshelf"))
        .arg("--version")
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).expect("UTF-8"),
        format!("whyshelf {}\n", env!("CARGO_PKG_VERSION"))
    );
}
