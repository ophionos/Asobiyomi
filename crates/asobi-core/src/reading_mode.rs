//! How one manga is read: between our number (`reader_flags`, app/src/screens/reader.cpp) and Mihon's, which is field 103 of a backup.
//!
//! | Bits | Ours | Bits | Mihon's |
//! |---|---|---|---|
//! | 0-1 | 1 left to right, 2 right to left, 3 a long strip | 0-2 | 1, 2 the same, 3 single pages downward, 4 a long strip, 5 one with gaps |
//! | 2-4 | page size, 1 to 4 | 3-5 | how the screen is turned |
//! | 8 | its pages were tall | | |
//! | 9 | gaps, if it is a strip; without a mode, Mihon's "downward", which we only keep | | |
//! | 10-12 | how Mihon turns the screen | | |
//!
//! Mihon looks at its own bits only and leaves the others alone. So ours travel with it: page size in 16-18, tall pages in 19.

const MODE: i64 = 3;
const STRIP: i64 = 3;
const TALL: i64 = 1 << 8;
const OTHER: i64 = 1 << 9;

/// Three bits.
fn part(number: i64, at: u32) -> i64 {
    number >> at & 7
}

fn page_size(number: i64, at: u32) -> i64 {
    Some(part(number, at)).filter(|size| *size <= 4).unwrap_or(0)
}

pub(crate) fn from_mihon(theirs: i64) -> i64 {
    let mode = match part(theirs, 0) {
        mode @ (1 | 2) => mode,
        3 => OTHER,
        4 => STRIP,
        5 => STRIP | OTHER,
        _ => 0,
    };
    mode | page_size(theirs, 16) << 2 | (theirs >> 19 & 1) * TALL | part(theirs, 3) << 10
}

pub(crate) fn to_mihon(ours: i64) -> i64 {
    let mode = match (ours & MODE, ours & OTHER != 0) {
        (0, true) => 3,
        (STRIP, false) => 4,
        (STRIP, true) => 5,
        (mode, _) => mode,
    };
    mode | part(ours, 10) << 3 | page_size(ours, 2) << 16 | i64::from(ours & TALL != 0) << 19
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_of_mihons_modes_with_each_way_to_turn_the_screen() {
        for (theirs, ours) in [(0, 0), (1, 1), (2, 2), (3, OTHER), (4, STRIP), (5, STRIP | OTHER)] {
            for turned in 0..=6 {
                let number = theirs | turned << 3;
                assert_eq!(from_mihon(number), ours | turned << 10, "{number:#x}");
                assert_eq!(to_mihon(from_mihon(number)), number, "{number:#x}");
            }
        }
        assert_eq!((from_mihon(6), from_mihon(7)), (0, 0), "Mihon has no such mode");
    }

    #[test]
    fn each_of_ours() {
        for (ours, theirs) in [(0, 0), (1, 1), (2, 2), (STRIP, 4), (STRIP | OTHER, 5)] {
            for size in 0..=4 {
                for tall in [0, TALL] {
                    let number = ours | size << 2 | tall;
                    assert_eq!(to_mihon(number) & 0x3f, theirs, "what Mihon sees of {number:#x}");
                    assert_eq!(from_mihon(to_mihon(number)), number, "{number:#x}");
                }
            }
        }
    }

    #[test]
    fn numbers_that_were_copied_untranslated() {
        // A turned screen looked like a page size that doesn't exist.
        assert_eq!(to_mihon(0x28 | 2), 2 | 2 << 16);
        assert_eq!(to_mihon(0x18 | 1), 1);
    }
}
