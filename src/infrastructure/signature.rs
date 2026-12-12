use windows::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCRYPT_SHA256_ALG_HANDLE,
    BCryptDestroyKey, BCryptHash, BCryptImportKeyPair, BCryptVerifySignature,
};

use crate::application::ports::SignatureCheck;

const PUBLIC_KEY: &[u8] = include_bytes!("../../assets/update-key.pub");
const SHA256_BYTES: usize = 32;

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
    fn changed_content_or_a_changed_signature_is_refused() {
        let mut forged = signature();
        forged[0] ^= 1;

        assert!(!PublishedKey.is_authentic(b"capta updatE", &signature()));
        assert!(!PublishedKey.is_authentic(SIGNED, &forged));
        assert!(!PublishedKey.is_authentic(SIGNED, &[]));
    }
}
