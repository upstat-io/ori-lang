// A program takes these lines in under a name that it puts together.

define!(from_the_file = 14);

fn included(of: i64) -> i64 {
    of + from_the_file!()
}
