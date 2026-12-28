//! `unsafe` blocks that make no difference, together with one mistake so that nothing is built.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

unsafe fn careful(value: i32) -> i32 {
    value
}

#[target_feature(enable = "avx2")]
fn with_avx2() {}

#[target_feature(enable = "avx2")]
fn also_with_avx2() {
    unsafe { with_avx2() };
}

fn alone() {
    unsafe {}
    unsafe {
        alone();
    }
}

fn nested() -> i32 {
    unsafe {
        careful(1);
        unsafe { careful(2) }
    }
}

fn only_the_inner_one() -> i32 {
    unsafe {
        unsafe {
            careful(1);
        }
        unsafe { careful(2) }
    }
}

fn three_deep() {
    unsafe {
        unsafe {
            careful(1);
            unsafe {
                careful(2);
            }
        }
        careful(3);
    }
}

fn three_deep_with_a_gap() {
    unsafe {
        careful(1);
        unsafe {
            unsafe {
                careful(2);
            }
        }
    }
}

unsafe fn in_an_unsafe_function() {
    unsafe {
        careful(1);
    }
    unsafe {}
}

#[allow(unused_unsafe)]
fn allowed() {
    unsafe {}
    unsafe {
        #[warn(unused_unsafe)]
        unsafe {
            careful(1);
        }
    }
}

macro_rules! hidden {
    () => {
        unsafe {}
    };
}

fn in_a_macro() {
    hidden!();
}

fn not_unsafe_at_all() -> i32 {
    careful(1)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    alone();
    nested();
    only_the_inner_one();
    three_deep();
    three_deep_with_a_gap();
    unsafe { in_an_unsafe_function() };
    allowed();
    in_a_macro();
    unsafe { also_with_avx2() };
    not_unsafe_at_all()
}
