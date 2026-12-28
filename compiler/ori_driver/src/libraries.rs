//! Finds Rust's own libraries, which every program is checked against until ori builds `core` itself.

use std::path::{Path, PathBuf};

use rustc_session::Session;
use rustc_session::config::host_tuple;

/// The version of Rust that they have to be from, since it is the one of the front end.
const RELEASE: &str = env!("CFG_RELEASE");

/// What `core` is called in that version. The number is another one in every version.
const CORE: &str = "libcore-1d288395a3394ed3.rlib";

/// The folder that holds them, among other things: beside ori, or else where rustup keeps that version for whoever has
/// called. If they are in neither place, all places are given.
pub fn find() -> Result<PathBuf, Vec<PathBuf>> {
    let beside = std::env::current_exe().ok().and_then(|ori| Some(ori.parent()?.parent()?.to_path_buf()));
    let named = std::env::var_os("RUSTUP_HOME").filter(|home| !home.is_empty()).map(PathBuf::from);
    let rustup = named.or_else(|| Some(std::env::home_dir()?.join(".rustup")));
    let toolchain = rustup.map(|rustup| rustup.join("toolchains").join(format!("{RELEASE}-{}", host_tuple())));
    let mut places: Vec<PathBuf> = beside.into_iter().chain(toolchain).collect();
    match places.iter().position(|place| libraries(place).join(CORE).is_file()) {
        Some(at) => Ok(places.swap_remove(at)),
        None => Err(places),
    }
}

fn libraries(place: &Path) -> PathBuf {
    place.join("lib/rustlib").join(host_tuple()).join("lib")
}

/// Ends the session because they are in none of these places.
pub fn missing(sess: &Session, places: &[PathBuf]) -> ! {
    let mut error = sess.dcx().struct_fatal(format!("the libraries of Rust {RELEASE} were not found"));
    for place in places {
        error.note(format!("they are not in `{}`", libraries(place).display()));
    }
    error.help(format!("`rustup toolchain install {RELEASE} --profile minimal` installs them"));
    error.help("with `--sysroot`, ori takes them from another place");
    error.emit()
}
