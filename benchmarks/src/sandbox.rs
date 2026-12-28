//! What stands around a program that somebody else has written.
//!
//! It sees the system's libraries, an empty folder in memory and nothing else: no network, no files of the person, no
//! other processes and no programs to start. Whatever it starts ends with it.

use std::path::Path;
use std::process::Command;

use crate::launch::Limits;
use crate::process::held_to_limits;

/// Where the program finds itself.
pub const PROGRAM: &str = "/program";

/// The command that starts the launcher inside, with the program beside it.
pub fn around(program: &Path, launcher: &Path, limits: &Limits) -> Command {
    let folder_bytes = (limits.file_mib << 20).to_string();
    let mut command = held_to_limits("bwrap");
    command.args(["--unshare-all", "--unshare-user", "--disable-userns", "--cap-drop", "ALL"]);
    command.args(["--die-with-parent", "--new-session", "--clearenv"]);
    command.args(["--setenv", "LANG", "C.UTF-8", "--setenv", "HOME", "/work"]);
    command.args(["--ro-bind", "/usr/lib64", "/usr/lib64", "--symlink", "usr/lib64", "/lib64"]);
    command.args(["--proc", "/proc", "--dev", "/dev"]);
    command.args(["--size", &folder_bytes, "--tmpfs", "/work", "--chdir", "/work"]);
    command.arg("--ro-bind").arg(launcher).arg("/launcher");
    command.arg("--ro-bind").arg(program).arg(PROGRAM);
    command.args(["--remount-ro", "/", "--", "/launcher"]);
    command
}
