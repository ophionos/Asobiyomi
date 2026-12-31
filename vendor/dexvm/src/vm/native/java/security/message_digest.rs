//! java.security.MessageDigest host shims.
//! Backing digests come from the RustCrypto crates.

use crate::vm::native::*;
use blake2::digest::consts::{U16, U20, U28, U32, U48, U64};
use blake2::{Blake2b, Blake2s};
use md5::Md5;
use ripemd::Ripemd160;
use sha1::Sha1;
use sha2::{Digest, Sha224, Sha256, Sha384, Sha512, Sha512_256};
use sha3::{Keccak256, Sha3_224, Sha3_256, Sha3_384, Sha3_512};

#[cfg(test)]
pub(crate) const ALGO_SHA256: u8 = 0;

type Digester = fn(&[u8]) -> Vec<u8>;

fn sum<D: Digest>(data: &[u8]) -> Vec<u8> {
    D::digest(data).to_vec()
}

/// Android's names, and other names for the same. The position is the code.
const ALGORITHMS: &[(&str, &[&str], Digester)] = &[
    ("SHA-256", &["SHA256"], sum::<Sha256>),
    ("SHA-1", &["SHA1", "SHA"], sum::<Sha1>),
    ("MD5", &["MD-5"], sum::<Md5>),
    ("SHA-384", &["SHA384"], sum::<Sha384>),
    ("SHA-512", &["SHA512"], sum::<Sha512>),
    ("SHA-224", &["SHA224"], sum::<Sha224>),
    ("SHA-512/256", &["SHA512/256", "SHA-512(256)"], sum::<Sha512_256>),
    ("SHA3-224", &[], sum::<Sha3_224>),
    ("SHA3-256", &[], sum::<Sha3_256>),
    ("SHA3-384", &[], sum::<Sha3_384>),
    ("SHA3-512", &[], sum::<Sha3_512>),
    ("KECCAK-256", &[], sum::<Keccak256>),
    ("BLAKE2B-160", &[], sum::<Blake2b<U20>>),
    ("BLAKE2B-256", &[], sum::<Blake2b<U32>>),
    ("BLAKE2B-384", &[], sum::<Blake2b<U48>>),
    ("BLAKE2B-512", &["BLAKE2B"], sum::<Blake2b<U64>>),
    ("BLAKE2S-128", &[], sum::<Blake2s<U16>>),
    ("BLAKE2S-160", &[], sum::<Blake2s<U20>>),
    ("BLAKE2S-224", &[], sum::<Blake2s<U28>>),
    ("BLAKE2S-256", &["BLAKE2S"], sum::<Blake2s<U32>>),
    ("RIPEMD160", &["RIPEMD-160"], sum::<Ripemd160>),
];

fn algo_code(name: &str) -> Option<u8> {
    let name = name.to_uppercase();
    ALGORITHMS
        .iter()
        .position(|(own, others, _)| *own == name || others.contains(&name.as_str()))
        .map(|code| code as u8)
}

pub(crate) fn algo_name(code: u8) -> &'static str {
    ALGORITHMS[code as usize].0
}

pub(crate) fn digest_of(algo: u8, data: &[u8]) -> Vec<u8> {
    ALGORITHMS[algo as usize].2(data)
}

pub(crate) fn bytes_of_jvalue(vm: &Vm, v: JValue) -> Option<Vec<u8>> {
    match payload(vm, v) {
        Some(Native::Array(ArrayData::Byte(bs))) => Some(bs.iter().map(|&b| b as u8).collect()),
        _ => None,
    }
}

pub(crate) fn byte_array(vm: &mut Vm, bytes: Vec<u8>) -> Result<JValue, NatErr> {
    let data = bytes.into_iter().map(|b| b as i8).collect::<Vec<_>>();
    alloc_arr(vm, "B", data.len(), move || ArrayData::Byte(data))
}

fn unknown_algorithm(vm: &mut Vm, name: &str) -> NatErr {
    let class = "Ljava/security/NoSuchAlgorithmException;";
    NatErr::Throw(vm.throwable_of(class, format!("{name} MessageDigest not available")))
}

pub(crate) fn md_get_instance(vm: &mut Vm, args: &[JValue]) -> R {
    let name = jstr(vm, args[0])?;
    let algo = algo_code(&name).ok_or_else(|| unknown_algorithm(vm, &name))?;
    alloc(
        vm,
        "Ljava/security/MessageDigest;",
        Native::MessageDigest {
            algo,
            buf: Vec::new(),
        },
    )
}

pub(crate) fn md_init(vm: &mut Vm, args: &[JValue]) -> R {
    let name = jstr(vm, args[1])?;
    let algo = algo_code(&name).ok_or_else(|| unknown_algorithm(vm, &name))?;
    let JValue::Obj(id) = args[0] else {
        return Err(npe(vm));
    };
    vm.arena.objects[id as usize].native = Some(Native::MessageDigest {
        algo,
        buf: Vec::new(),
    });
    Ok(JValue::Null)
}

pub(crate) fn md_update(vm: &mut Vm, args: &[JValue]) -> R {
    let input = bytes_of_jvalue(vm, args[1]).ok_or_else(|| npe(vm))?;
    let Some(Native::MessageDigest { buf, .. }) = payload_mut(vm, args[0]) else {
        return Err(npe(vm));
    };
    buf.extend_from_slice(&input);
    Ok(JValue::Null)
}

pub(crate) fn md_update_range(vm: &mut Vm, args: &[JValue]) -> R {
    let input = bytes_of_jvalue(vm, args[1]).ok_or_else(|| npe(vm))?;
    let off = int_of(vm, args[2]).max(0) as usize;
    let len = int_of(vm, args[3]).max(0) as usize;
    let Some(Native::MessageDigest { buf, .. }) = payload_mut(vm, args[0]) else {
        return Err(npe(vm));
    };
    let end = off.saturating_add(len).min(input.len());
    buf.extend_from_slice(&input[off.min(input.len())..end]);
    Ok(JValue::Null)
}

fn md_finalize(vm: &mut Vm, args: &[JValue], extra: &[u8]) -> Result<JValue, NatErr> {
    let (algo, buf) = match payload(vm, args[0]) {
        Some(Native::MessageDigest { algo, buf }) => (*algo, buf.clone()),
        _ => return Err(npe(vm)),
    };
    let mut data = buf;
    data.extend_from_slice(extra);
    let out = digest_of(algo, &data);
    if let Some(Native::MessageDigest { buf, .. }) = payload_mut(vm, args[0]) {
        buf.clear();
    }
    byte_array(vm, out)
}

pub(crate) fn md_digest(vm: &mut Vm, args: &[JValue]) -> R {
    md_finalize(vm, args, &[])
}

pub(crate) fn md_digest_input(vm: &mut Vm, args: &[JValue]) -> R {
    let input = bytes_of_jvalue(vm, args[1]).ok_or_else(|| npe(vm))?;
    md_finalize(vm, args, &input)
}

pub(crate) fn md_reset(vm: &mut Vm, args: &[JValue]) -> R {
    let Some(Native::MessageDigest { buf, .. }) = payload_mut(vm, args[0]) else {
        return Err(npe(vm));
    };
    buf.clear();
    Ok(JValue::Null)
}

pub(crate) fn md_get_algorithm(vm: &mut Vm, args: &[JValue]) -> R {
    let algo = match payload(vm, args[0]) {
        Some(Native::MessageDigest { algo, .. }) => *algo,
        _ => return Err(npe(vm)),
    };
    Ok(new_str(vm, algo_name(algo)))
}

fn md_get_digest_length(vm: &mut Vm, args: &[JValue]) -> R {
    let algo = match payload(vm, args[0]) {
        Some(Native::MessageDigest { algo, .. }) => *algo,
        _ => return Err(npe(vm)),
    };
    Ok(JValue::Int(digest_of(algo, &[]).len() as i32))
}

fn md_digest_into(vm: &mut Vm, args: &[JValue]) -> R {
    let (algo, input) = match payload(vm, args[0]) {
        Some(Native::MessageDigest { algo, buf }) => (*algo, buf.clone()),
        _ => return Err(npe(vm)),
    };
    let digest = digest_of(algo, &input);
    let offset = usize::try_from(int_of(vm, args[2])).unwrap_or(usize::MAX);
    let requested = usize::try_from(int_of(vm, args[3])).unwrap_or(0);
    let digest_len = digest.len();
    {
        let Some(Native::Array(ArrayData::Byte(output))) = payload_mut(vm, args[1]) else {
            return Err(npe(vm));
        };
        if requested < digest_len || offset.saturating_add(digest_len) > output.len() {
            return Err(iae(vm, "digest output buffer is too small"));
        }
        for (dst, src) in output[offset..offset + digest_len].iter_mut().zip(digest) {
            *dst = src as i8;
        }
    }
    if let Some(Native::MessageDigest { buf, .. }) = payload_mut(vm, args[0]) {
        buf.clear();
    }
    Ok(JValue::Int(digest_len as i32))
}

/// Native methods for Ljava/security/MessageDigest;
pub(crate) const TABLE: &[NativeEntry] = &[
    ne!(
        "Ljava/security/MessageDigest;",
        "getInstance",
        "(Ljava/lang/String;)Ljava/security/MessageDigest;",
        false,
        md_get_instance
    ),
    ne!(
        "Ljava/security/MessageDigest;",
        "<init>",
        "(Ljava/lang/String;)V",
        true,
        md_init
    ),
    ne!(
        "Ljava/security/MessageDigest;",
        "update",
        "([B)V",
        true,
        md_update
    ),
    ne!(
        "Ljava/security/MessageDigest;",
        "update",
        "([BII)V",
        true,
        md_update_range
    ),
    ne!(
        "Ljava/security/MessageDigest;",
        "digest",
        "()[B",
        true,
        md_digest
    ),
    ne!(
        "Ljava/security/MessageDigest;",
        "digest",
        "([B)[B",
        true,
        md_digest_input
    ),
    ne!(
        "Ljava/security/MessageDigest;",
        "reset",
        "()V",
        true,
        md_reset
    ),
    ne!(
        "Ljava/security/MessageDigest;",
        "getAlgorithm",
        "()Ljava/lang/String;",
        true,
        md_get_algorithm
    ),
    ne!(
        "Ljava/security/MessageDigest;",
        "getDigestLength",
        "()I",
        true,
        md_get_digest_length
    ),
    ne!(
        "Ljava/security/MessageDigest;",
        "digest",
        "([BII)I",
        true,
        md_digest_into
    ),
];

#[cfg(test)]
mod every_algorithm {
    use super::*;

    // From Python's hashlib, and the published examples for the last two.
    const ABC: &[(&str, &str)] = &[
        ("SHA-1", "a9993e364706816aba3e25717850c26c9cd0d89d"),
        ("sha1", "a9993e364706816aba3e25717850c26c9cd0d89d"),
        ("MD5", "900150983cd24fb0d6963f7d28e17f72"),
        ("SHA-224", "23097d223405d8228642a477bda255b32aadbce4bda0b3f7e36c9da7"),
        ("SHA-256", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        ("SHA-384", "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"),
        ("SHA-512", "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"),
        ("SHA-512/256", "53048e2681941ef99b2e29b76b4c7dabe4c2d0c634fc6d46e0e2f13107e7af23"),
        ("SHA3-224", "e642824c3f8cf24ad09234ee7d3c766fc9a3a5168d0c94ad73b46fdf"),
        ("SHA3-256", "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532"),
        ("SHA3-384", "ec01498288516fc926459f58e2c6ad8df9b473cb0fc08c2596da7cf0e49be4b298d88cea927ac7f539f1edf228376d25"),
        ("SHA3-512", "b751850b1a57168a5693cd924b6b096e08f621827444f70d884f5d0240d2712e10e116e9192af3c91a7ec57647e3934057340b4cf408d5a56592f8274eec53f0"),
        ("BLAKE2b-160", "384264f676f39536840523f284921cdc68b6846b"),
        ("BLAKE2b-256", "bddd813c634239723171ef3fee98579b94964e3bb1cb3e427262c8c068d52319"),
        ("BLAKE2b-384", "6f56a82c8e7ef526dfe182eb5212f7db9df1317e57815dbda46083fc30f54ee6c66ba83be64b302d7cba6ce15bb556f4"),
        ("BLAKE2b-512", "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d17d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923"),
        ("BLAKE2s-128", "aa4938119b1dc7b87cbad0ffd200d0ae"),
        ("BLAKE2s-160", "5ae3b99be29b01834c3b508521ede60438f8de17"),
        ("BLAKE2s-224", "0b033fc226df7abde29f67a05d3dc62cf271ef3dfea4d387407fbd55"),
        ("BLAKE2s-256", "508c5e8c327c14e2e1a72ba34eeb452f37458b209ed63a294d999b4c86675982"),
        ("KECCAK-256", "4e03657aea45a94fc7d47ba826c8d667c0d1e6e33a64a036ec44f58fa12d6c45"),
        ("RIPEMD160", "8eb208f7e05d987a9b044a8e98c6b087f15a0bfc"),
    ];

    #[test]
    fn makes_the_right_sum() {
        for (name, right) in ABC {
            let code = algo_code(name).unwrap_or_else(|| panic!("no {name}"));
            let made: String = digest_of(code, b"abc").iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(&made, right, "{name}");
        }
        assert!(algo_code("no such thing").is_none());
    }

    #[test]
    fn an_extension_gets_one() {
        let mut vm = Vm::new(Vec::new(), Box::new(std::io::sink())).unwrap();
        let name = vm.alloc_string("BLAKE2b-256");
        let digest = vm
            .invoke_static("Ljava/security/MessageDigest;", "getInstance", "(Ljava/lang/String;)Ljava/security/MessageDigest;", vec![name])
            .unwrap();
        assert!(matches!(vm.invoke_virtual_args(digest, "getDigestLength", "()I", vec![]), Ok(JValue::Int(32))));
    }
}
