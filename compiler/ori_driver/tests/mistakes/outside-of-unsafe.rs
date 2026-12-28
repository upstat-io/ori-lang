//! Calls to unsafe functions outside of `unsafe`.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

unsafe extern "C" {
    fn abs(value: i32) -> i32;
    safe fn labs(value: i64) -> i64;
}

unsafe fn careful(value: i32) -> i32 {
    value
}

mod inner {
    pub unsafe fn careful() {}
}

fn safe() -> i32 {
    inner::careful();
    labs(3);
    careful(abs(2)) + unsafe { careful(3) }
}

unsafe fn in_an_unsafe_function() {
    careful(1);
    unsafe {
        careful(2);
    }
}

#[deny(unsafe_op_in_unsafe_fn)]
unsafe fn in_an_unsafe_function_where_it_is_forbidden() {
    careful(1);
}

#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn in_an_unsafe_function_where_it_is_allowed() {
    careful(1);
}

macro_rules! call {
    ($function:ident) => {
        $function(1)
    };
}

fn in_a_macro() {
    call!(careful);
}

fn in_a_condition() {
    if careful(1) == 1 {
        while abs(3) > 2 {}
    }
}

unsafe fn around() {
    fn inside() {
        careful(1);
    }
    unsafe {
        fn deeper_inside() {
            careful(1);
        }
    }
}

trait Careful {
    unsafe fn alone();
    unsafe fn with(self, other: i32) -> i32;
}

impl Careful for i32 {
    unsafe fn alone() {}
    unsafe fn with(self, other: i32) -> i32 {
        self.with(other) + unsafe { self.with(other) }
    }
}

fn methods() {
    i32::alone();
    <i32 as Careful>::with(1, 2);
    1.with(2);
    unsafe { 1.with(2) };
}

#[target_feature(enable = "avx2")]
fn with_avx2() {}

#[target_feature(enable = "avx2,bmi2")]
fn with_avx2_and_bmi2() {
    with_avx2();
}

#[target_feature(enable = "avx2")]
fn too_few_features() {
    with_avx2_and_bmi2();
}

#[target_feature(enable = "avx2,bmi2,popcnt")]
fn with_three() {}

#[target_feature(enable = "sse2")]
fn with_sse2() {}

#[target_feature(enable = "sse2,fxsr,avx2")]
fn with_two_of_the_build() {}

#[target_feature(enable = "avx2")]
unsafe fn unsafe_with_avx2() {}

fn features() {
    with_avx2();
    with_avx2_and_bmi2();
    with_three();
    with_sse2();
    with_two_of_the_build();
    unsafe_with_avx2();
    unsafe { with_avx2() };
}

#[allow(unsafe_op_in_unsafe_fn)]
fn features_where_it_is_allowed() {
    with_avx2();
}

unsafe fn features_in_an_unsafe_function() {
    with_avx2();
    with_sse2();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
