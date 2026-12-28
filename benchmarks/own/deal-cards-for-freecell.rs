//! Deals the cards for the games 1 and 617 of FreeCell as Microsoft's program does, and counts in how many of the games
//! from 1 to 32000 an ace is dealt last. The deck is kept in six words, ten cards to each.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, space};

/// The suit and the rank of a card from 0, the ace of clubs, to 51, the king of spades.
fn show(card: u64) {
    let rank = (card / 4) as u8;
    let suit = card % 4;
    put(if rank == 0 {
        b'A'
    } else if rank < 9 {
        b'1' + rank
    } else if rank == 9 {
        b'T'
    } else if rank == 10 {
        b'J'
    } else if rank == 11 {
        b'Q'
    } else {
        b'K'
    });
    put(if suit == 0 {
        b'C'
    } else if suit == 1 {
        b'D'
    } else if suit == 2 {
        b'H'
    } else {
        b'S'
    });
}

/// Ten cards in a row, of which this is the first.
fn cards_from(first: u64) -> u64 {
    let mut cards = 0;
    let mut place = 0;
    while place < 10 {
        cards |= (first + place) << (place * 6);
        place += 1;
    }
    cards
}

/// Deals a game and gives the card that is dealt last.
fn deal(game: u32, shown: bool) -> u64 {
    let mut a = cards_from(0);
    let mut b = cards_from(10);
    let mut c = cards_from(20);
    let mut d = cards_from(30);
    let mut e = cards_from(40);
    let mut f = 50 | 51 << 6;
    /// Does the same with the word that holds a card, whichever it is.
    macro_rules! at {
        ($index:expr, $word:ident => $do:expr) => {{
            let which = $index / 10;
            if which == 0 {
                let $word = a;
                a = $do;
            } else if which == 1 {
                let $word = b;
                b = $do;
            } else if which == 2 {
                let $word = c;
                c = $do;
            } else if which == 3 {
                let $word = d;
                d = $do;
            } else if which == 4 {
                let $word = e;
                e = $do;
            } else {
                let $word = f;
                f = $do;
            }
        }};
    }
    let mut state = game;
    let mut left = 52;
    let mut card = 0;
    while left > 0 {
        state = ((state as u64 * 214_013 + 2_531_011) & 0x7fff_ffff) as u32;
        let chosen = (state >> 16) % left;
        let last;
        at!(left - 1, word => {
            last = word >> ((left - 1) % 10 * 6) & 63;
            word
        });
        at!(chosen, word => {
            let place = chosen % 10 * 6;
            card = word >> place & 63;
            word & !(63 << place) | last << place
        });
        left -= 1;
        if shown {
            show(card);
            if left % 8 == 4 {
                line();
            } else {
                space();
            }
        }
    }
    if shown {
        line();
    }
    card
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    deal(1, true);
    deal(617, true);
    let mut aces = 0;
    let mut game = 1;
    while game <= 32_000 {
        aces += (deal(game, false) < 4) as u64;
        game += 1;
    }
    number(aces);
    line();
    0
}
