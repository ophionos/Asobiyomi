//! Who signed an APK, and whether it is still what they signed: Android's signature schemes 2 and 3
//! (https://source.android.com/docs/security/features/apksigning/v2). dexvm doesn't check this, and an extension is code from the
//! internet, so nothing is opened before [`signer`] agrees.
//!
//! Stricter than Android where that costs nothing: every signature that the file has must be right, not only the strongest, and there
//! is exactly one signer.

use rsa::pkcs8::DecodePublicKey;
use rsa::signature::Verifier;
use sha2::{Digest, Sha256, Sha512};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not an APK, or cut off.
    Damaged,
    /// Without a signature of scheme 2 or 3.
    Unsigned,
    /// Changed after it was signed, or the signature is false.
    Wrong,
    /// Signed in a way we can't check.
    Unknown,
}

type Result<T> = std::result::Result<T, Refused>;

const SCHEME_2: u32 = 0x7109_871a;
const SCHEME_3: u32 = 0xf053_68c0;
/// A note inside the signed part of scheme 2: the file was signed with this newer scheme too.
const ALSO_SIGNED_WITH: u32 = 0xbeef_f00d;

/// The SHA-256 of the certificate of whoever signed this file, in small hexadecimal letters: what a store calls its signing key.
pub fn signer(apk: &[u8]) -> Result<String> {
    let parts = Parts::find(apk)?;
    let mut key = None;
    // The newer scheme last: after a change of keys it names the new one.
    // Android also wants the old key's consent to that change. We don't look for it: whoever we name did sign exactly this file.
    for scheme in [SCHEME_2, SCHEME_3] {
        let mut blocks = parts.blocks.iter().filter(|(id, _)| *id == scheme);
        if let Some((_, block)) = blocks.next() {
            key = Some(check(block, scheme, &parts)?);
            if blocks.next().is_some() {
                return Err(Refused::Wrong);
            }
        }
    }
    key.ok_or(Refused::Unsigned)
}

/// An APK is a ZIP file with the signatures between its files and its table of contents.
struct Parts<'a> {
    files: &'a [u8],
    contents: &'a [u8],
    /// The ZIP's last part, as it was before the signatures were put in.
    end: Vec<u8>,
    blocks: Vec<(u32, &'a [u8])>,
}

fn u32_at(b: &[u8], at: usize) -> Result<usize> {
    let bytes = b.get(at..at.checked_add(4).ok_or(Refused::Damaged)?).ok_or(Refused::Damaged)?;
    Ok(u32::from_le_bytes(bytes.try_into().map_err(|_| Refused::Damaged)?) as usize)
}

fn u64_at(b: &[u8], at: usize) -> Result<usize> {
    let bytes = b.get(at..at.checked_add(8).ok_or(Refused::Damaged)?).ok_or(Refused::Damaged)?;
    usize::try_from(u64::from_le_bytes(bytes.try_into().map_err(|_| Refused::Damaged)?)).map_err(|_| Refused::Damaged)
}

impl<'a> Parts<'a> {
    fn find(apk: &'a [u8]) -> Result<Parts<'a>> {
        // The end is 22 bytes and a comment, whose length it names.
        let last = apk.len().checked_sub(22).ok_or(Refused::Damaged)?;
        let end = (last.saturating_sub(0xffff)..=last)
            .rev()
            .find(|&at| apk[at..].starts_with(b"PK\x05\x06") && usize::from(u16::from_le_bytes([apk[at + 20], apk[at + 21]])) == last - at)
            .ok_or(Refused::Damaged)?;
        let contents = u32_at(apk, end + 16)?;
        if contents.checked_add(u32_at(apk, end + 12)?) != Some(end) {
            return Err(Refused::Damaged);
        }
        // Before it: a length, the blocks, the same length, and 16 letters.
        let magic = contents.checked_sub(16).ok_or(Refused::Unsigned)?;
        if &apk[magic..contents] != b"APK Sig Block 42" {
            return Err(Refused::Unsigned);
        }
        let size = u64_at(apk, magic.checked_sub(8).ok_or(Refused::Damaged)?)?;
        let start = contents.checked_sub(size).and_then(|s| s.checked_sub(8)).ok_or(Refused::Damaged)?;
        if size < 24 || u64_at(apk, start)? != size {
            return Err(Refused::Damaged);
        }
        let mut rest = &apk[start + 8..magic - 8];
        let mut blocks = Vec::new();
        while !rest.is_empty() {
            let length = u64_at(rest, 0)?;
            let block = rest.get(8..).and_then(|r| r.get(..length)).filter(|b| b.len() >= 4).ok_or(Refused::Damaged)?;
            blocks.push((u32_at(block, 0)? as u32, &block[4..]));
            rest = &rest[8 + length..];
        }
        let mut tail = apk[end..].to_vec();
        tail[16..20].copy_from_slice(&(start as u32).to_le_bytes());
        Ok(Parts { files: &apk[..start], contents: &apk[contents..end], end: tail, blocks })
    }

    /// The hash of everything but the signatures, over pieces of 1 MB.
    fn digest<D: Digest>(&self) -> Vec<u8> {
        let mut count = 0u32;
        let mut hashes = Vec::new();
        for part in [self.files, self.contents, &self.end] {
            for piece in part.chunks(1 << 20) {
                let hash = D::new().chain_update([0xa5]).chain_update((piece.len() as u32).to_le_bytes()).chain_update(piece);
                hashes.extend_from_slice(&hash.finalize());
                count += 1;
            }
        }
        D::new().chain_update([0x5a]).chain_update(count.to_le_bytes()).chain_update(hashes).finalize().to_vec()
    }
}

/// Takes one part from the front: four bytes of length, then the part.
fn take<'a>(from: &mut &'a [u8]) -> Result<&'a [u8]> {
    let length = u32_at(from, 0)?;
    let part = from[4..].get(..length).ok_or(Refused::Damaged)?;
    *from = &from[4 + length..];
    Ok(part)
}

/// A list of (algorithm, bytes).
fn pairs(mut list: &[u8]) -> Result<Vec<(u32, &[u8])>> {
    let mut found = Vec::new();
    while !list.is_empty() {
        let mut pair = take(&mut list)?;
        let algorithm = u32_at(pair, 0)? as u32;
        pair = &pair[4..];
        found.push((algorithm, take(&mut pair)?));
    }
    Ok(found)
}

fn check(mut block: &[u8], scheme: u32, parts: &Parts) -> Result<String> {
    let mut signers = take(&mut block)?;
    let mut signer = take(&mut signers)?;
    if !signers.is_empty() {
        return Err(Refused::Unknown);
    }
    let signed = take(&mut signer)?;
    let mut versions: &[u8] = &[];
    if scheme == SCHEME_3 {
        // For which versions of Android. The same is inside the signed part.
        (versions, signer) = signer.split_at_checked(8).ok_or(Refused::Damaged)?;
    }
    let signatures = pairs(take(&mut signer)?)?;
    let key = take(&mut signer)?;

    let mut inside = signed;
    let digests = pairs(take(&mut inside)?)?;
    let mut certificates = take(&mut inside)?;
    let certificate = take(&mut certificates)?;

    if signatures.is_empty() {
        return Err(Refused::Unsigned);
    }
    // Otherwise someone could take the stronger one out.
    if !signatures.iter().map(|s| s.0).eq(digests.iter().map(|d| d.0)) {
        return Err(Refused::Wrong);
    }
    // Each one costs a hash of the whole file: thousands of the same would keep us busy for minutes.
    if signatures.iter().map(|s| s.0).collect::<BTreeSet<_>>().len() != signatures.len() {
        return Err(Refused::Wrong);
    }
    if scheme == SCHEME_3 {
        if inside.get(..8) != Some(versions) {
            return Err(Refused::Wrong);
        }
    } else if !parts.blocks.iter().any(|(id, _)| *id == SCHEME_3) {
        // Otherwise someone could take the newer scheme out, and with it a change of keys.
        let mut notes = take(&mut inside)?;
        while !notes.is_empty() {
            let note = take(&mut notes)?;
            if u32_at(note, 0)? as u32 == ALSO_SIGNED_WITH && u32_at(note, 4)? == 3 {
                return Err(Refused::Wrong);
            }
        }
    }
    let mut checked = false;
    for ((algorithm, signature), (_, digest)) in signatures.iter().zip(&digests) {
        // The same signature over a hash made for Android's own disk check. We can't use it, and don't need it.
        if matches!(algorithm, 0x0421 | 0x0423 | 0x0425) {
            continue;
        }
        if !verify(*algorithm, key, signed, signature)? {
            return Err(Refused::Wrong);
        }
        let ours = if matches!(algorithm, 0x0102 | 0x0104 | 0x0202) { parts.digest::<Sha512>() } else { parts.digest::<Sha256>() };
        if ours != *digest {
            return Err(Refused::Wrong);
        }
        checked = true;
    }
    if !checked {
        return Err(Refused::Unknown);
    }
    if key_of(certificate).ok_or(Refused::Damaged)? != key {
        return Err(Refused::Wrong);
    }
    Ok(Sha256::digest(certificate).iter().map(|b| format!("{b:02x}")).collect())
}

fn verify(algorithm: u32, key: &[u8], text: &[u8], signature: &[u8]) -> Result<bool> {
    let rsa = || rsa::PublicKey::from_public_key_der(key).map_err(|_| Refused::Unknown);
    let ecdsa = || p256::ecdsa::VerifyingKey::from_public_key_der(key).map_err(|_| Refused::Unknown);
    macro_rules! rsa_check {
        ($scheme:ident, $hash:ty) => {{
            let signature = rsa::$scheme::Signature::try_from(signature).map_err(|_| Refused::Damaged)?;
            rsa::$scheme::VerifyingKey::<$hash>::new(rsa()?).verify(text, &signature).is_ok()
        }};
    }
    Ok(match algorithm {
        0x0101 => rsa_check!(pss, Sha256),
        0x0102 => rsa_check!(pss, Sha512),
        0x0103 => rsa_check!(pkcs1v15, Sha256),
        0x0104 => rsa_check!(pkcs1v15, Sha512),
        0x0201 => {
            let signature = p256::ecdsa::DerSignature::try_from(signature).map_err(|_| Refused::Damaged)?;
            ecdsa()?.verify(text, &signature).is_ok()
        }
        _ => return Err(Refused::Unknown),
    })
}

/// The public key inside a certificate (X.509, in DER).
fn key_of(certificate: &[u8]) -> Option<&[u8]> {
    let (_, body, _) = element(certificate)?;
    let (_, mut fields, _) = element(body)?;
    // The version is optional. Then number, algorithm, issuer, dates and subject come before the key.
    if fields.first() == Some(&0xa0) {
        fields = element(fields)?.2;
    }
    for _ in 0..5 {
        fields = element(fields)?.2;
    }
    let (whole, _, _) = element(fields)?;
    Some(whole)
}

/// The first element of a DER text: all of it, its content, and what follows.
fn element(der: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let first = usize::from(*der.get(1)?);
    let (start, length) = if first < 0x80 {
        (2, first)
    } else {
        let count = first & 0x7f;
        if count == 0 || count > 4 {
            return None;
        }
        (2 + count, der.get(2..2 + count)?.iter().fold(0, |l, b| l << 8 | usize::from(*b)))
    };
    let end = start.checked_add(length)?;
    Some((der.get(..end)?, &der[start..end], &der[end..]))
}

#[cfg(test)]
#[path = "signature_tests.rs"]
mod tests;
