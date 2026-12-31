use super::{signer, Refused, SCHEME_2, SCHEME_3};
use sha2::{Digest, Sha256, Sha512};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// A key and its certificate, made for this run by openssl.
struct Key {
    file: PathBuf,
    public: Vec<u8>,
    certificate: Vec<u8>,
}

fn openssl(args: &[&str]) -> Vec<u8> {
    let out = Command::new("openssl").args(args).output().expect("openssl");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    out.stdout
}

fn key(name: &str, kind: &[&str]) -> Key {
    let folder = std::env::temp_dir().join(format!("asobi-keys-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(name);
    let path = file.to_str().unwrap().to_string();
    openssl(&[&["genpkey", "-out", &path], kind].concat());
    Key {
        public: openssl(&["pkey", "-in", &path, "-pubout", "-outform", "DER"]),
        certificate: openssl(&["req", "-new", "-x509", "-key", &path, "-subj", "/CN=test", "-days", "9", "-outform", "DER"]),
        file,
    }
}

fn keys() -> &'static [Key; 3] {
    static KEYS: OnceLock<[Key; 3]> = OnceLock::new();
    KEYS.get_or_init(|| {
        let rsa = ["-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048"];
        let ec = ["-algorithm", "EC", "-pkeyopt", "ec_paramgen_curve:P-256"];
        [key("one", &rsa), key("two", &rsa), key("ec", &ec)]
    })
}

fn sign(key: &Key, algorithm: u32, text: &[u8]) -> Vec<u8> {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let file = key.file.with_extension(COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string());
    std::fs::write(&file, text).unwrap();
    let hash = if matches!(algorithm, 0x0102 | 0x0104) { "-sha512" } else { "-sha256" };
    let mut args = vec!["dgst", hash, "-sign", key.file.to_str().unwrap()];
    if algorithm < 0x0103 {
        args.extend(["-sigopt", "rsa_padding_mode:pss", "-sigopt", "rsa_pss_saltlen:digest"]);
    }
    args.push(file.to_str().unwrap());
    openssl(&args)
}

fn long(parts: &[&[u8]]) -> Vec<u8> {
    let all = parts.concat();
    [(all.len() as u32).to_le_bytes().as_slice(), &all].concat()
}

/// A ZIP file as far as signatures are concerned: files, table of contents, end.
fn zip(size: usize) -> (Vec<u8>, Vec<u8>) {
    ((0..size).map(|i| i as u8).collect(), b"the table of contents".to_vec())
}

fn end(contents: &[u8], at: usize) -> Vec<u8> {
    let mut end = b"PK\x05\x06".to_vec();
    end.extend([0; 8]);
    end.extend((contents.len() as u32).to_le_bytes());
    end.extend((at as u32).to_le_bytes());
    end.extend([3, 0, b'a', b'b', b'c']);
    end
}

fn digest(parts: &[&[u8]], long: bool) -> Vec<u8> {
    let hash = |t: &[u8]| if long { Sha512::digest(t).to_vec() } else { Sha256::digest(t).to_vec() };
    let pieces: Vec<&[u8]> = parts.iter().flat_map(|p| p.chunks(1 << 20)).collect();
    let mut all = [&[0x5a], (pieces.len() as u32).to_le_bytes().as_slice()].concat();
    for p in pieces {
        all.extend(hash(&[&[0xa5], (p.len() as u32).to_le_bytes().as_slice(), p].concat()));
    }
    hash(&all)
}

struct Signing<'a> {
    scheme: u32,
    key: &'a Key,
    /// Whose certificate it claims.
    claims: &'a Key,
    algorithms: &'a [u32],
    /// Says in its signed part that scheme 3 is there too.
    names_scheme_3: bool,
}

fn block(s: &Signing, digest: impl Fn(bool) -> Vec<u8>) -> Vec<u8> {
    let digests: Vec<Vec<u8>> = (s.algorithms.iter())
        .map(|a| long(&[&a.to_le_bytes(), &long(&[&digest(matches!(a, 0x0102 | 0x0104))])]))
        .collect();
    let digests = long(&digests.iter().map(Vec::as_slice).collect::<Vec<_>>());
    let versions: &[u8] = if s.scheme == SCHEME_3 { &[24, 0, 0, 0, 255, 255, 255, 127] } else { &[] };
    let note = long(&[&0xbeef_f00du32.to_le_bytes(), &3u32.to_le_bytes()]);
    let notes = if s.names_scheme_3 { long(&[&note]) } else { long(&[]) };
    let signed = [digests, long(&[&long(&[&s.claims.certificate])]), versions.to_vec(), notes].concat();
    let signatures: Vec<Vec<u8>> =
        s.algorithms.iter().map(|a| long(&[&a.to_le_bytes(), &long(&[&sign(s.key, *a, &signed)])])).collect();
    let signatures = long(&signatures.iter().map(Vec::as_slice).collect::<Vec<_>>());
    long(&[&long(&[&long(&[&signed]), versions, &signatures, &long(&[&s.key.public])])])
}

fn apk(size: usize, signings: &[Signing]) -> Vec<u8> {
    let (files, contents) = zip(size);
    let unsigned_end = end(&contents, files.len());
    let mut pairs = Vec::new();
    for s in signings {
        let block = block(s, |long| digest(&[&files, &contents, &unsigned_end], long));
        pairs.extend((block.len() as u64 + 4).to_le_bytes());
        pairs.extend(s.scheme.to_le_bytes());
        pairs.extend(block);
    }
    let size = (pairs.len() as u64 + 24).to_le_bytes();
    let start = [files, size.to_vec(), pairs, size.to_vec(), b"APK Sig Block 42".to_vec()].concat();
    let end = end(&contents, start.len());
    [start, contents, end].concat()
}

fn name(key: &Key) -> String {
    Sha256::digest(&key.certificate).iter().map(|b| format!("{b:02x}")).collect()
}

fn one(scheme: u32, algorithms: &[u32]) -> Signing<'_> {
    Signing { scheme, key: &keys()[0], claims: &keys()[0], algorithms, names_scheme_3: false }
}

#[test]
fn every_kind_of_signature() {
    let [first, _, ec] = keys();
    // More than one piece of 1 MB.
    for size in [100, (1 << 20) + 5] {
        for scheme in [SCHEME_2, SCHEME_3] {
            for algorithms in [&[0x0101u32][..], &[0x0102], &[0x0103], &[0x0104], &[0x0103, 0x0104], &[0x0103, 0x0421]] {
                assert_eq!(signer(&apk(size, &[one(scheme, algorithms)])), Ok(name(first)), "{algorithms:x?}");
            }
            let s = Signing { scheme, key: ec, claims: ec, algorithms: &[0x0201], names_scheme_3: false };
            assert_eq!(signer(&apk(size, &[s])), Ok(name(ec)));
        }
    }
    assert_eq!(signer(&apk(9, &[one(SCHEME_2, &[0x0103]), one(SCHEME_3, &[0x0103])])), Ok(name(first)));
}

#[test]
fn no_byte_can_be_changed() {
    let good = apk(300, &[one(SCHEME_2, &[0x0103]), one(SCHEME_3, &[0x0101])]);
    let right = signer(&good).unwrap();
    let end_of_block = good.len() - 25 - zip(300).1.len();
    for i in 0..good.len() {
        for flip in [1, 0x80] {
            let mut changed = good.clone();
            changed[i] ^= flip;
            match signer(&changed) {
                Err(_) => {}
                // Between the files and the table of contents. A few bytes there aren't signed, such as a block's number: then the
                // other block still has to agree with every byte outside.
                Ok(name) => assert!((300..end_of_block).contains(&i) && name == right, "byte {i}"),
            }
        }
        assert!(signer(&good[..i]).is_err(), "cut at {i}");
    }
    assert!(signer(&[good.as_slice(), b"x"].concat()).is_err());
    assert!(signer(&[b"x".as_slice(), &good].concat()).is_err());
}

#[test]
fn someone_elses_signature() {
    let [first, second, _] = keys();
    let other = Signing { scheme: SCHEME_2, key: second, claims: second, algorithms: &[0x0103], names_scheme_3: false };
    assert_eq!(signer(&apk(300, &[other])), Ok(name(second)), "right, but not the store's key");
    // Signed with the second key while showing the first one's certificate.
    let liar = Signing { scheme: SCHEME_2, key: second, claims: first, algorithms: &[0x0103], names_scheme_3: false };
    assert_eq!(signer(&apk(300, &[liar])), Err(Refused::Wrong));
    assert_eq!(signer(&apk(300, &[])), Err(Refused::Unsigned));
    assert_eq!(signer(&apk(300, &[one(SCHEME_2, &[0x0103]), one(SCHEME_2, &[0x0103])])), Err(Refused::Wrong));
    assert_eq!(signer(&apk(300, &[one(SCHEME_2, &[0x0421])])), Err(Refused::Unknown));
    assert_eq!(signer(b""), Err(Refused::Damaged));
}

/// The real files, and apksigner's opinion of them would be the same: they were installed on Android.
#[test]
fn the_test_extensions_have_one_signer() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let files = std::fs::read_dir(folder).expect("run tools/fetch-fixtures.sh first").map(|f| f.unwrap().path());
    let names: Vec<_> = files.filter(|f| f.extension().is_some_and(|e| e == "apk")).map(|f| signer(&std::fs::read(f).unwrap())).collect();
    assert_eq!(names.len(), 4);
    assert!(names.iter().all(|n| n.is_ok() && *n == names[0]), "{names:?}");
}

#[test]
fn the_newer_scheme_cannot_be_taken_out() {
    let old = || Signing { names_scheme_3: true, ..one(SCHEME_2, &[0x0103]) };
    assert_eq!(signer(&apk(300, &[old(), one(SCHEME_3, &[0x0103])])), Ok(name(&keys()[0])));
    assert_eq!(signer(&apk(300, &[old()])), Err(Refused::Wrong));
}

#[test]
fn the_same_signature_again_and_again() {
    for scheme in [SCHEME_2, SCHEME_3] {
        assert_eq!(signer(&apk(300, &[one(scheme, &[0x0103, 0x0103])])), Err(Refused::Wrong));
    }
}

/// Bytes between the files and the table of contents aren't signed. Whoever opens the file afterwards must not find another ZIP there.
#[test]
fn a_zip_hidden_among_the_signatures_is_not_opened() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let files = std::fs::read_dir(folder).expect("run tools/fetch-fixtures.sh first").map(|f| f.unwrap().path());
    for file in files.filter(|f| f.extension().is_some_and(|e| e == "apk")) {
        hide_a_zip_in(&std::fs::read(file).unwrap());
    }
}

fn hide_a_zip_in(real: &[u8]) {
    let code = |apk: &[u8]| {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(apk.to_vec())).unwrap();
        let mut code = Vec::new();
        std::io::Read::read_to_end(&mut zip.by_name("classes.dex").unwrap(), &mut code).unwrap();
        (zip.len(), code)
    };
    let end = real.len() - 22;
    assert!(real[end..].starts_with(b"PK\x05\x06"), "without a comment");
    let contents = u32::from_le_bytes(real[end + 16..end + 20].try_into().unwrap()) as usize;
    let size = u64::from_le_bytes(real[contents - 24..contents - 16].try_into().unwrap()) as usize;
    let start = contents - size - 8;

    // A whole ZIP with one file, "classes.dex", that says "evil". Its last part claims a comment up to the end of the file, or none.
    for comment in [0, 24 + (real.len() - contents)] {
        let mut hidden = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(&mut hidden);
        writer.start_file("classes.dex", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut writer, b"evil").unwrap();
        writer.finish().unwrap();
        let mut hidden = hidden.into_inner();
        assert_eq!(code(&hidden), (1, b"evil".to_vec()));
        let at = hidden.len() - 2;
        hidden[at..].copy_from_slice(&u16::try_from(comment).unwrap().to_le_bytes());

        let more = (size + 12 + hidden.len()) as u64;
        let mut file = [&real[..start], &more.to_le_bytes(), &real[start + 8..contents - 24]].concat();
        file.extend((hidden.len() as u64 + 4).to_le_bytes());
        file.extend(0x1234_5678u32.to_le_bytes());
        file.extend(&hidden);
        file.extend(more.to_le_bytes());
        file.extend(b"APK Sig Block 42");
        let new_contents = file.len() as u32;
        file.extend(&real[contents..]);
        let end = file.len() - 22;
        file[end + 16..end + 20].copy_from_slice(&new_contents.to_le_bytes());

        assert_eq!(signer(&file), signer(real), "Android allows other blocks there");
        assert_eq!(code(&file), code(real));
    }
}
