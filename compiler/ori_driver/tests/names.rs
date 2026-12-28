//! A program without mistakes never pays for what only messages need.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use support::{Folder, ori, text};

/// Uses things that libraries offer under another path than where they are defined.
const PROGRAM: &str = "
#![no_std]
#![no_main]

use core::net::Ipv4Addr;

#[link(name = \"c\")]
unsafe extern \"C\" {
    fn putchar(character: i32) -> i32;
    fn abort() -> !;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { abort() }
}

fn pass_on(address: *const Ipv4Addr, _: *mut core::sync::atomic::AtomicU8) -> *const Ipv4Addr {
    address
}

#[unsafe(no_mangle)]
extern \"C\" fn main() -> i32 {
    unsafe { putchar('.' as i32) }
}
";

/// To name something as its users would write it, the front end walks through everything that all libraries offer. ori
/// itself notices that at the end if there was no message to justify it.
#[test]
fn nothing_is_named_as_in_a_message() {
    let folder = Folder::new("names");
    let source = folder.file("program.rs");
    std::fs::write(&source, PROGRAM).unwrap();
    let output = ori().args(["-A", "dead_code"]).arg(&source).arg("-o").arg(folder.file("program")).output().unwrap();
    assert!(output.status.success() && output.stderr.is_empty(), "{}", text(&output));
}
