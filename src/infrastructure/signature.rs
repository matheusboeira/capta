use windows::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_FLAGS, BCRYPT_HASH_HANDLE, BCRYPT_KEY_HANDLE,
    BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash, BCryptDestroyKey, BCryptFinishHash, BCryptHash,
    BCryptHashData, BCryptImportKeyPair, BCryptVerifySignature,
};

use crate::application::ports::SignatureCheck;

pub const SHA256_BYTES: usize = 32;

const PUBLIC_KEY: &[u8] = include_bytes!("../../assets/update-key.pub");

pub struct PublishedKey;

impl SignatureCheck for PublishedKey {
    fn is_authentic(&self, content: &[u8], signature: &[u8]) -> bool {
        let Some(digest) = sha256(content) else {
            return false;
        };

        let mut key = BCRYPT_KEY_HANDLE::default();
        let imported = unsafe {
            BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut key, PUBLIC_KEY, 0)
        };

        if imported.is_err() {
            return false;
        }

        let verified = unsafe { BCryptVerifySignature(key, None, &digest, signature, BCRYPT_FLAGS::default()) };
        let _ = unsafe { BCryptDestroyKey(key) };

        verified.is_ok()
    }
}

pub struct Sha256(BCRYPT_HASH_HANDLE);

impl Sha256 {
    pub fn new() -> Option<Sha256> {
        let mut hash = BCRYPT_HASH_HANDLE::default();
        let created = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, None, None, 0) };

        created.is_ok().then_some(Sha256(hash))
    }

    pub fn add(&mut self, content: &[u8]) -> Option<()> {
        unsafe { BCryptHashData(self.0, content, 0) }.is_ok().then_some(())
    }

    pub fn finish(self) -> Option<[u8; SHA256_BYTES]> {
        let mut digest = [0; SHA256_BYTES];

        unsafe { BCryptFinishHash(self.0, &mut digest, 0) }.is_ok().then_some(digest)
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

fn sha256(content: &[u8]) -> Option<[u8; SHA256_BYTES]> {
    let mut digest = [0; SHA256_BYTES];

    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, content, &mut digest) }.is_ok().then_some(digest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIGNED: &[u8] = b"capta update";
    const SIGNATURE: &str = "e42fe18e8e7c52f4a261d27104174c27d581cd6bbac678d473eebaa0a16d0732e5347debf0fd96c19a38a890279f57d9c973d21495e1bad91cfa3a3993e2518d";

    fn signature() -> Vec<u8> {
        (0..SIGNATURE.len()).step_by(2).map(|at| u8::from_str_radix(&SIGNATURE[at..at + 2], 16).unwrap()).collect()
    }

    #[test]
    fn content_signed_with_the_private_key_is_authentic() {
        assert!(PublishedKey.is_authentic(SIGNED, &signature()));
    }

    #[test]
    fn content_added_in_pieces_has_the_digest_of_the_whole() {
        let mut pieces = Sha256::new().unwrap();
        SIGNED.chunks(5).for_each(|piece| pieces.add(piece).unwrap());

        assert_eq!(pieces.finish(), sha256(SIGNED));
    }

    #[test]
    fn changed_content_or_a_changed_signature_is_refused() {
        let mut forged = signature();
        forged[0] ^= 1;

        assert!(!PublishedKey.is_authentic(b"capta updatE", &signature()));
        assert!(!PublishedKey.is_authentic(SIGNED, &forged));
        assert!(!PublishedKey.is_authentic(SIGNED, &[]));
    }
}
