//! `okio.Utf8`: how many bytes a text takes as UTF-8, or a part of it. In Kotlin it is `"text".utf8Size()`.

use crate::vm::native::*;

/// Half of a surrogate pair counts as one byte: okio writes a `?` for it.
fn bytes_of(units: &[u16]) -> i64 {
    char::decode_utf16(units.iter().copied()).map(|c| c.map_or(1, |c| c.len_utf8() as i64)).sum()
}

fn size_of_part(vm: &mut Vm, text: JValue, begin: Option<i32>, end: Option<i32>) -> R {
    let units = u16(&jstr(vm, text)?);
    let (begin, length) = (begin.unwrap_or(0), units.len() as i32);
    let end = end.unwrap_or(length);
    if begin < 0 {
        return Err(iae(vm, format!("beginIndex < 0: {begin}")));
    }
    if end < begin {
        return Err(iae(vm, format!("endIndex < beginIndex: {end} < {begin}")));
    }
    if end > length {
        return Err(iae(vm, format!("endIndex > string.length: {end} > {length}")));
    }
    Ok(JValue::Long(bytes_of(&units[begin as usize..end as usize])))
}

fn size(vm: &mut Vm, args: &[JValue]) -> R {
    let place = |i: usize| args.get(i).map(|&v| int_of(vm, v));
    let (begin, end) = (place(1), place(2));
    size_of_part(vm, args[0], begin, end)
}

/// What Kotlin calls when `begin` or `end` is left out: bits 1 and 2 of the fourth argument say which. The text itself has no bit,
/// because in Kotlin the function belongs to it.
fn size_default(vm: &mut Vm, args: &[JValue]) -> R {
    let left_out = int_of(vm, args[3]);
    let begin = (left_out & 1 == 0).then(|| int_of(vm, args[1]));
    let end = (left_out & 2 == 0).then(|| int_of(vm, args[2]));
    size_of_part(vm, args[0], begin, end)
}

pub(crate) const TABLE: &[NativeEntry] = &[
    ne!("Lokio/Utf8;", "size", "(Ljava/lang/String;)J", false, size),
    ne!("Lokio/Utf8;", "size", "(Ljava/lang/String;II)J", false, size),
    ne!("Lokio/Utf8;", "size$default", "(Ljava/lang/String;IIILjava/lang/Object;)J", false, size_default),
];
