//! The rest of okio's `Buffer`, `BufferedSink` and `BufferedSource`: extensions that speak a binary format (Protobuf) use them freely.

use super::*;

fn put(vm: &mut Vm, sink: JValue, bytes: &[u8]) -> R {
    sink_bytes(vm, sink)?.extend_from_slice(bytes);
    Ok(sink)
}

fn itself(_vm: &mut Vm, args: &[JValue]) -> R {
    Ok(args[0])
}

fn write_byte(vm: &mut Vm, args: &[JValue]) -> R {
    put(vm, args[0], &[int_of(vm, args[1]) as u8])
}
fn write_short(vm: &mut Vm, args: &[JValue]) -> R {
    put(vm, args[0], &(int_of(vm, args[1]) as i16).to_be_bytes())
}
fn write_short_le(vm: &mut Vm, args: &[JValue]) -> R {
    put(vm, args[0], &(int_of(vm, args[1]) as i16).to_le_bytes())
}
fn write_int(vm: &mut Vm, args: &[JValue]) -> R {
    put(vm, args[0], &int_of(vm, args[1]).to_be_bytes())
}
fn write_int_le(vm: &mut Vm, args: &[JValue]) -> R {
    put(vm, args[0], &int_of(vm, args[1]).to_le_bytes())
}
fn write_long(vm: &mut Vm, args: &[JValue]) -> R {
    put(vm, args[0], &long_of(vm, args[1]).to_be_bytes())
}
fn write_long_le(vm: &mut Vm, args: &[JValue]) -> R {
    put(vm, args[0], &long_of(vm, args[1]).to_le_bytes())
}
fn write_decimal(vm: &mut Vm, args: &[JValue]) -> R {
    put(vm, args[0], long_of(vm, args[1]).to_string().as_bytes())
}
fn write_hexadecimal(vm: &mut Vm, args: &[JValue]) -> R {
    put(vm, args[0], format!("{:x}", long_of(vm, args[1])).as_bytes())
}

fn part<'a, T>(vm: &mut Vm, all: &'a [T], start: i64, end: i64) -> Result<&'a [T], NatErr> {
    let range = usize::try_from(start).ok().zip(usize::try_from(end).ok());
    match range.and_then(|(start, end)| all.get(start..end)) {
        Some(part) => Ok(part),
        None => Err(iae(vm, format!("{start} to {end} of {}", all.len()))),
    }
}

/// `write(ByteString, offset, count)`
fn write_byte_string(vm: &mut Vm, args: &[JValue]) -> R {
    let bytes = byte_string_bytes(vm, &args[1..]).ok_or_else(|| npe(vm))?;
    if args.len() < 4 {
        return put(vm, args[0], &bytes);
    }
    let start = i64::from(int_of(vm, args[2]));
    let end = start + i64::from(int_of(vm, args[3]));
    let bytes = part(vm, &bytes, start, end)?;
    put(vm, args[0], bytes)
}

/// A part of a string, counted in Java's characters.
fn substring(vm: &mut Vm, args: &[JValue]) -> Result<String, NatErr> {
    let text: Vec<u16> = jstr(vm, args[1])?.encode_utf16().collect();
    let (start, end) = (int_of(vm, args[2]), int_of(vm, args[3]));
    Ok(String::from_utf16_lossy(part(vm, &text, start.into(), end.into())?))
}

fn write_utf8_part(vm: &mut Vm, args: &[JValue]) -> R {
    let text = substring(vm, args)?;
    put(vm, args[0], text.as_bytes())
}

fn write_code_point(vm: &mut Vm, args: &[JValue]) -> R {
    // A half of a pair can't be written; okio writes a question mark too.
    let letter = u32::try_from(int_of(vm, args[1])).ok().and_then(char::from_u32).unwrap_or('?');
    put(vm, args[0], letter.to_string().as_bytes())
}

fn encoded(vm: &mut Vm, text: &str, charset: JValue) -> Result<Vec<u8>, NatErr> {
    let charset = jstr(vm, charset)?;
    Ok(encode_bytes(text, &charset).into_iter().map(|b| b as u8).collect())
}

fn write_string(vm: &mut Vm, args: &[JValue]) -> R {
    let text = jstr(vm, args[1])?;
    let bytes = encoded(vm, &text, args[2])?;
    put(vm, args[0], &bytes)
}

fn write_string_part(vm: &mut Vm, args: &[JValue]) -> R {
    let text = substring(vm, args)?;
    let bytes = encoded(vm, &text, args[4])?;
    put(vm, args[0], &bytes)
}

fn unread(vm: &mut Vm, source: JValue) -> Result<usize, NatErr> {
    match payload(vm, source) {
        Some(Native::OkioBuf { bytes, pos }) => Ok(bytes.len() - pos),
        _ => Err(npe(vm)),
    }
}

/// `write(Source, count)`
fn write_source(vm: &mut Vm, args: &[JValue]) -> R {
    let count = count_of(vm, &args[1..])?;
    let bytes = okio_read_n(vm, args[1], count)?;
    put(vm, args[0], &bytes)
}

fn write_all(vm: &mut Vm, args: &[JValue]) -> R {
    let count = unread(vm, args[1])?;
    let bytes = okio_read_n(vm, args[1], count)?;
    put(vm, args[0], &bytes)?;
    Ok(JValue::Long(count as i64))
}

fn write_buffer(vm: &mut Vm, args: &[JValue]) -> R {
    write_source(vm, args)?;
    Ok(JValue::Null)
}

fn clear(vm: &mut Vm, args: &[JValue]) -> R {
    match payload_mut(vm, args[0]) {
        Some(Native::OkioBuf { bytes, pos }) => {
            bytes.clear();
            *pos = 0;
            Ok(JValue::Null)
        }
        _ => Err(npe(vm)),
    }
}

fn all_unread(vm: &mut Vm, source: JValue) -> Result<Vec<u8>, NatErr> {
    match payload(vm, source) {
        Some(Native::OkioBuf { bytes, pos }) => Ok(bytes[*pos..].to_vec()),
        _ => Err(npe(vm)),
    }
}

fn copy(vm: &mut Vm, args: &[JValue]) -> R {
    let bytes = all_unread(vm, args[0])?;
    alloc(vm, "Lokio/Buffer;", Native::OkioBuf { bytes, pos: 0 })
}

/// What the buffer holds, without reading it.
fn snapshot(vm: &mut Vm, args: &[JValue]) -> R {
    let mut bytes = all_unread(vm, args[0])?;
    if let Some(count) = args.get(1) {
        let count = int_of(vm, *count);
        bytes = part(vm, &bytes, 0, count.into())?.to_vec();
    }
    byte_string_alloc(vm, bytes)
}

macro_rules! digests {
    ($($name:ident: $digest:ty;)*) => {
        $(fn $name(vm: &mut Vm, args: &[JValue]) -> R {
            let bytes = all_unread(vm, args[0])?;
            byte_string_alloc(vm, <$digest>::digest(&bytes).to_vec())
        })*
    };
}
digests! { md5: md5::Md5; sha1: sha1::Sha1; sha256: Sha256; sha512: Sha512; }

fn same(vm: &mut Vm, args: &[JValue]) -> R {
    let same = match (payload(vm, args[0]), payload(vm, args[1])) {
        (Some(Native::OkioBuf { bytes: a, pos: i }), Some(Native::OkioBuf { bytes: b, pos: j })) => a[*i..] == b[*j..],
        _ => false,
    };
    Ok(JValue::Int(i32::from(same)))
}

/// How many are asked for, or all there are.
fn count_of(vm: &mut Vm, args: &[JValue]) -> Result<usize, NatErr> {
    match args.get(1) {
        Some(count) => match usize::try_from(long_of(vm, *count)) {
            Ok(count) => Ok(count.min(usize::MAX / 2)),
            Err(_) => Err(iae(vm, "byteCount < 0")),
        },
        None => unread(vm, args[0]),
    }
}

fn read_byte_string(vm: &mut Vm, args: &[JValue]) -> R {
    let count = count_of(vm, args)?;
    let bytes = okio_read_n(vm, args[0], count)?;
    byte_string_alloc(vm, bytes)
}

/// `readString(charset)` and `readString(count, charset)`
fn read_string(vm: &mut Vm, args: &[JValue]) -> R {
    let (count, charset) = args.split_at(args.len() - 1);
    let count = count_of(vm, count)?;
    let charset = jstr(vm, charset[0])?;
    let bytes: Vec<i8> = okio_read_n(vm, args[0], count)?.into_iter().map(|b| b as i8).collect();
    let text = decode_bytes(&bytes, &charset);
    Ok(new_str(vm, &text))
}

fn read_short(vm: &mut Vm, args: &[JValue]) -> R {
    let b = okio_read_n(vm, args[0], 2)?;
    Ok(JValue::Int(i16::from_be_bytes([b[0], b[1]]).into()))
}
fn read_short_le(vm: &mut Vm, args: &[JValue]) -> R {
    let b = okio_read_n(vm, args[0], 2)?;
    Ok(JValue::Int(i16::from_le_bytes([b[0], b[1]]).into()))
}

/// A line without its end. `None` when there is no line end.
fn line(vm: &mut Vm, source: JValue) -> Result<Option<String>, NatErr> {
    let bytes = all_unread(vm, source)?;
    let Some(end) = bytes.iter().position(|b| *b == b'\n') else { return Ok(None) };
    okio_read_n(vm, source, end + 1)?;
    let text = &bytes[..end];
    Ok(Some(String::from_utf8_lossy(text.strip_suffix(b"\r").unwrap_or(text)).into_owned()))
}

fn read_line(vm: &mut Vm, args: &[JValue]) -> R {
    let text = match line(vm, args[0])? {
        Some(text) => text,
        None if unread(vm, args[0])? == 0 => return Ok(JValue::Null),
        None => {
            let count = unread(vm, args[0])?;
            String::from_utf8_lossy(&okio_read_n(vm, args[0], count)?).into_owned()
        }
    };
    Ok(new_str(vm, &text))
}

fn end_of_file(vm: &mut Vm) -> NatErr {
    NatErr::Throw(vm.throwable_of("Ljava/io/EOFException;", "end of buffer"))
}

fn read_line_strict(vm: &mut Vm, args: &[JValue]) -> R {
    match line(vm, args[0])? {
        Some(text) => Ok(new_str(vm, &text)),
        None => Err(end_of_file(vm)),
    }
}

/// The number at the start, in digits.
fn read_number(vm: &mut Vm, source: JValue, base: u32) -> R {
    let bytes = all_unread(vm, source)?;
    let sign = usize::from(base == 10 && bytes.first() == Some(&b'-'));
    let length = sign + bytes[sign..].iter().take_while(|b| char::from(**b).is_digit(base)).count();
    let text = std::str::from_utf8(&bytes[..length]).unwrap_or_default();
    let number = if base == 16 { u64::from_str_radix(text, 16).map(|n| n as i64) } else { text.parse() };
    let Ok(number) = number else {
        return Err(NatErr::Throw(vm.throwable_of("Ljava/lang/NumberFormatException;", format!("not a number: '{text}'"))));
    };
    okio_read_n(vm, source, length)?;
    Ok(JValue::Long(number))
}
fn read_decimal(vm: &mut Vm, args: &[JValue]) -> R {
    read_number(vm, args[0], 10)
}
fn read_hexadecimal(vm: &mut Vm, args: &[JValue]) -> R {
    read_number(vm, args[0], 16)
}

/// `read(byte[])`, `read(byte[], offset, count)`: as many as there are, -1 at the end.
fn read_array(vm: &mut Vm, args: &[JValue]) -> R {
    let length = bytes_of(vm, args[1]).ok_or_else(|| npe(vm))?.len();
    let (start, count) = match args {
        [_, _, start, count] => (int_of(vm, *start) as usize, int_of(vm, *count) as usize),
        _ => (0, length),
    };
    if start.checked_add(count).is_none_or(|end| end > length) {
        return Err(iae(vm, "byte range out of bounds"));
    }
    let count = count.min(unread(vm, args[0])?);
    if count == 0 && length > 0 {
        return Ok(JValue::Int(-1));
    }
    let bytes = okio_read_n(vm, args[0], count)?;
    if let Some(Native::Array(ArrayData::Byte(array))) = payload_mut(vm, args[1]) {
        array[start..start + count].iter_mut().zip(bytes).for_each(|(to, from)| *to = from as i8);
    }
    Ok(JValue::Int(count as i32))
}

/// `readFully(byte[])`: all of it, or an error.
fn read_fully(vm: &mut Vm, args: &[JValue]) -> R {
    let length = bytes_of(vm, args[1]).ok_or_else(|| npe(vm))?.len();
    if unread(vm, args[0])? < length {
        return Err(end_of_file(vm));
    }
    read_array(vm, args)?;
    Ok(JValue::Null)
}

/// `readFully(Buffer, count)`
fn read_fully_into(vm: &mut Vm, args: &[JValue]) -> R {
    let count = count_of(vm, &[args[0], args[2]])?;
    let bytes = okio_read_n(vm, args[0], count)?;
    put(vm, args[1], &bytes)?;
    Ok(JValue::Null)
}

fn require(vm: &mut Vm, args: &[JValue]) -> R {
    if count_of(vm, args)? > unread(vm, args[0])? {
        return Err(end_of_file(vm));
    }
    Ok(JValue::Null)
}

/// `indexOf`, for a byte or a `ByteString`, from the start or a later place.
fn index_of(vm: &mut Vm, args: &[JValue]) -> R {
    let wanted = match args[1] {
        JValue::Obj(_) => byte_string_bytes(vm, &args[1..]).ok_or_else(|| npe(vm))?,
        byte => vec![int_of(vm, byte) as u8],
    };
    let from = args.get(2).map_or(0, |from| long_of(vm, *from).max(0) as usize);
    let bytes = all_unread(vm, args[0])?;
    let found = if wanted.is_empty() {
        None
    } else {
        bytes.get(from..).and_then(|rest| rest.windows(wanted.len()).position(|part| part == wanted))
    };
    Ok(JValue::Long(found.map_or(-1, |at| (from + at) as i64)))
}

/// A sink's calls return the sink. `Buffer` has each of them twice: returning a `Buffer`, and as the interface says.
macro_rules! writes {
    ($($name:literal $args:literal $native:ident,)*) => {
        const WRITES: &[NativeEntry] = &[$(
            ne!("Lokio/BufferedSink;", $name, concat!("(", $args, ")Lokio/BufferedSink;"), true, $native),
            ne!("Lokio/Buffer;", $name, concat!("(", $args, ")Lokio/BufferedSink;"), true, $native),
            ne!("Lokio/Buffer;", $name, concat!("(", $args, ")Lokio/Buffer;"), true, $native),
        )*];
    };
}
writes! {
    "write" "[B" okio_sink_write_bytes,
    "write" "[BII" okio_sink_write_bytes,
    "write" "Lokio/ByteString;" write_byte_string,
    "write" "Lokio/ByteString;II" write_byte_string,
    "write" "Lokio/Source;J" write_source,
    "writeByte" "I" write_byte,
    "writeShort" "I" write_short,
    "writeShortLe" "I" write_short_le,
    "writeInt" "I" write_int,
    "writeIntLe" "I" write_int_le,
    "writeLong" "J" write_long,
    "writeLongLe" "J" write_long_le,
    "writeDecimalLong" "J" write_decimal,
    "writeHexadecimalUnsignedLong" "J" write_hexadecimal,
    "writeUtf8" "Ljava/lang/String;" okio_sink_write_utf8,
    "writeUtf8" "Ljava/lang/String;II" write_utf8_part,
    "writeUtf8CodePoint" "I" write_code_point,
    "writeString" "Ljava/lang/String;Ljava/nio/charset/Charset;" write_string,
    "writeString" "Ljava/lang/String;IILjava/nio/charset/Charset;" write_string_part,
    "emit" "" itself,
    "emitCompleteSegments" "" itself,
}

/// Calls that a source and a buffer have in common.
macro_rules! reads {
    ($($name:literal $sig:literal $native:ident,)*) => {
        const READS: &[NativeEntry] = &[$(
            ne!("Lokio/BufferedSource;", $name, $sig, true, $native),
            ne!("Lokio/Buffer;", $name, $sig, true, $native),
        )*];
    };
}
reads! {
    "read" "([B)I" read_array,
    "read" "([BII)I" read_array,
    "readFully" "([B)V" read_fully,
    "readFully" "(Lokio/Buffer;J)V" read_fully_into,
    "readByteString" "()Lokio/ByteString;" read_byte_string,
    "readByteString" "(J)Lokio/ByteString;" read_byte_string,
    "readString" "(Ljava/nio/charset/Charset;)Ljava/lang/String;" read_string,
    "readString" "(JLjava/nio/charset/Charset;)Ljava/lang/String;" read_string,
    "readShort" "()S" read_short,
    "readShortLe" "()S" read_short_le,
    "readUtf8Line" "()Ljava/lang/String;" read_line,
    "readUtf8LineStrict" "()Ljava/lang/String;" read_line_strict,
    "readDecimalLong" "()J" read_decimal,
    "readHexadecimalUnsignedLong" "()J" read_hexadecimal,
    "require" "(J)V" require,
    "indexOf" "(BJ)J" index_of,
    "indexOf" "(Lokio/ByteString;)J" index_of,
    "indexOf" "(Lokio/ByteString;J)J" index_of,
}

const REST: &[NativeEntry] = &[
    ne!("Lokio/BufferedSink;", "writeAll", "(Lokio/Source;)J", true, write_all),
    ne!("Lokio/BufferedSink;", "write", "(Lokio/Buffer;J)V", true, write_buffer),
    ne!("Lokio/BufferedSink;", "getBuffer", "()Lokio/Buffer;", true, itself),
    ne!("Lokio/BufferedSink;", "buffer", "()Lokio/Buffer;", true, itself),
    ne!("Lokio/Buffer;", "getBuffer", "()Lokio/Buffer;", true, itself),
    ne!("Lokio/Buffer;", "buffer", "()Lokio/Buffer;", true, itself),
    ne!("Lokio/Buffer;", "flush", "()V", true, okio_flush),
    ne!("Lokio/Buffer;", "clear", "()V", true, clear),
    ne!("Lokio/Buffer;", "copy", "()Lokio/Buffer;", true, copy),
    ne!("Lokio/Buffer;", "clone", "()Lokio/Buffer;", true, copy),
    ne!("Lokio/Buffer;", "clone", "()Ljava/lang/Object;", true, copy),
    ne!("Lokio/Buffer;", "snapshot", "()Lokio/ByteString;", true, snapshot),
    ne!("Lokio/Buffer;", "snapshot", "(I)Lokio/ByteString;", true, snapshot),
    ne!("Lokio/Buffer;", "md5", "()Lokio/ByteString;", true, md5),
    ne!("Lokio/Buffer;", "sha1", "()Lokio/ByteString;", true, sha1),
    ne!("Lokio/Buffer;", "sha256", "()Lokio/ByteString;", true, sha256),
    ne!("Lokio/Buffer;", "sha512", "()Lokio/ByteString;", true, sha512),
    ne!("Lokio/Buffer;", "equals", "(Ljava/lang/Object;)Z", true, same),
];

pub(crate) const TABLES: &[&[NativeEntry]] = &[WRITES, READS, REST];

#[cfg(test)]
mod tests {
    use super::*;

    const SINK: &str = "Lokio/BufferedSink;";

    fn hex(vm: &mut Vm, buffer: JValue) -> String {
        all_unread(vm, buffer).unwrap().iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Every way to write, called as an extension does: on a `Buffer`, by the name that the interface or the class has.
    #[test]
    fn a_buffer_is_a_sink() {
        let mut vm = Vm::new(Vec::new(), Box::new(Vec::new())).unwrap();
        let vm = &mut vm;
        let text = new_str(vm, "a\u{e9}\u{1F600}b");
        let latin = alloc(vm, "Ljava/nio/charset/Charset;", Native::Str("ISO-8859-1".into())).unwrap();
        let bytes = byte_string_alloc(vm, vec![1, 2, 3]).unwrap();
        let int = JValue::Int;
        for (name, sig, args, expected) in [
            ("writeByte", "I", vec![int(0x1ff)], "ff"),
            ("writeShort", "I", vec![int(0x0102)], "0102"),
            ("writeShortLe", "I", vec![int(0x0102)], "0201"),
            ("writeInt", "I", vec![int(-2)], "fffffffe"),
            ("writeIntLe", "I", vec![int(-2)], "feffffff"),
            ("writeLong", "J", vec![JValue::Long(1)], "0000000000000001"),
            ("writeLongLe", "J", vec![JValue::Long(1)], "0100000000000000"),
            ("writeDecimalLong", "J", vec![JValue::Long(-12)], "2d3132"),
            ("writeHexadecimalUnsignedLong", "J", vec![JValue::Long(0xa1)], "6131"),
            ("writeUtf8", "Ljava/lang/String;II", vec![text, int(1), int(4)], "c3a9f09f9880"),
            ("writeUtf8CodePoint", "I", vec![int(0xe9)], "c3a9"),
            ("writeString", "Ljava/lang/String;IILjava/nio/charset/Charset;", vec![text, int(0), int(2), latin], "61e9"),
            ("write", "Lokio/ByteString;", vec![bytes], "010203"),
            ("write", "Lokio/ByteString;II", vec![bytes, int(1), int(2)], "0203"),
        ] {
            for returned in [SINK, "Lokio/Buffer;"] {
                let buffer = alloc(vm, "Lokio/Buffer;", Native::OkioBuf { bytes: Vec::new(), pos: 0 }).unwrap();
                let result = inv_virt(vm, buffer, name, &format!("({sig}){returned}"), &args).unwrap();
                assert_eq!((result, hex(vm, buffer).as_str()), (buffer, expected), "{name}({sig})");
            }
        }
    }

    #[test]
    fn a_buffer_is_read() {
        let mut vm = Vm::new(Vec::new(), Box::new(Vec::new())).unwrap();
        let vm = &mut vm;
        let bytes = b"one\r\ntwo\n-42;ff;\x01\x02rest".to_vec();
        let buffer = alloc(vm, "Lokio/Buffer;", Native::OkioBuf { bytes, pos: 0 }).unwrap();
        let mut call = |name: &str, sig: &str, args: &[JValue]| inv_virt(vm, buffer, name, sig, args).unwrap();
        let line = [call("readUtf8Line", "()Ljava/lang/String;", &[]), call("readUtf8LineStrict", "()Ljava/lang/String;", &[])];
        assert_eq!(call("readDecimalLong", "()J", &[]), JValue::Long(-42));
        assert_eq!(call("indexOf", "(BJ)J", &[JValue::Int(b';'.into()), JValue::Long(1)]), JValue::Long(3));
        call("readByte", "()B", &[]);
        assert_eq!(call("readHexadecimalUnsignedLong", "()J", &[]), JValue::Long(255));
        call("skip", "(J)V", &[JValue::Long(1)]);
        assert_eq!(call("readShort", "()S", &[]), JValue::Int(0x0102));
        let all = call("snapshot", "()Lokio/ByteString;", &[]);
        assert_eq!(call("indexOf", "(Lokio/ByteString;)J", &[all]), JValue::Long(0));
        let copy = call("copy", "()Lokio/Buffer;", &[]);
        assert_eq!(call("equals", "(Ljava/lang/Object;)Z", &[copy]), JValue::Int(1));
        let rest = call("readByteString", "()Lokio/ByteString;", &[]);
        assert_eq!(call("readUtf8Line", "()Ljava/lang/String;", &[]), JValue::Null);
        assert_eq!(line.map(|l| jstr(vm, l).unwrap()), ["one", "two"]);
        assert_eq!(byte_string_bytes(vm, &[rest]).unwrap(), b"rest");
        assert!(inv_virt(vm, buffer, "require", "(J)V", &[JValue::Long(1)]).is_err());
    }
}
