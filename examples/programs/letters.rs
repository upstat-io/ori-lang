#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {
    safe fn putchar(c: i32) -> i32;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut c = 'a';
    while c <= 'e' {
        putchar(c as i32);
        c = (c as u8 + 1) as char;
    }
    putchar('\n' as i32);
    0
}
