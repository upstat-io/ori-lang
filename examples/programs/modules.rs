#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

mod machine {
    #[cfg(target_pointer_width = "64")]
    pub fn bits() -> i32 {
        64
    }

    #[cfg(target_pointer_width = "32")]
    pub fn bits() -> i32 {
        32
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    machine::bits()
}
