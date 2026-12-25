//! Small crypto helpers: token vault (AES-256-GCM), hashing, HMAC signing.

use aes_gcm::{aead::Aead, Aes256Gcm, Key, KeyInit, Nonce};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// AES-256-GCM vault for channel tokens (ADR 012). Output is `nonce || ciphertext`.
#[derive(Clone)]
pub struct Vault {
    cipher: Aes256Gcm,
}

impl Vault {
    /// `key_b64` is a base64-encoded 32-byte key (from the server environment).
    pub fn from_base64(key_b64: &str) -> anyhow::Result<Self> {
        let raw = STANDARD.decode(key_b64.trim())?;
        anyhow::ensure!(raw.len() == 32, "TOKEN_ENC_KEY must decode to 32 bytes");
        Ok(Self {
            cipher: Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&raw)),
        })
    }

    pub fn encrypt(&self, plain: &str) -> Vec<u8> {
        let mut nonce = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce);
        let mut out = nonce.to_vec();
        out.extend(
            self.cipher
                .encrypt(Nonce::from_slice(&nonce), plain.as_bytes())
                .expect("aes-gcm encrypt"),
        );
        out
    }

    pub fn decrypt(&self, blob: &[u8]) -> anyhow::Result<String> {
        anyhow::ensure!(blob.len() > 12, "ciphertext too short");
        let (nonce, ct) = blob.split_at(12);
        let plain = self
            .cipher
            .decrypt(Nonce::from_slice(nonce), ct)
            .map_err(|_| anyhow::anyhow!("decryption failed (wrong key or corrupt data)"))?;
        Ok(String::from_utf8(plain)?)
    }
}

pub fn sha256_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// 256 bits of randomness, URL-safe. Used for sessions and webhook secrets.
pub fn random_token() -> String {
    let mut b = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut b);
    URL_SAFE_NO_PAD.encode(b)
}

/// Signature over `"{timestamp}.{body}"` so a captured body cannot be replayed later.
pub fn sign(secret: &str, timestamp: i64, body: &[u8]) -> String {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

/// Verify a signature and that the timestamp is within `max_skew_secs` of `now`.
pub fn verify(
    secret: &str,
    timestamp: i64,
    now: i64,
    body: &[u8],
    signature: &str,
    max_skew_secs: i64,
) -> bool {
    if (now - timestamp).abs() > max_skew_secs {
        return false;
    }
    sign(secret, timestamp, body)
        .as_bytes()
        .ct_eq(signature.as_bytes())
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_roundtrip_and_tamper() {
        let v = Vault::from_base64(&STANDARD.encode([7u8; 32])).unwrap();
        let blob = v.encrypt("123:secret");
        assert_eq!(v.decrypt(&blob).unwrap(), "123:secret");
        assert_ne!(v.encrypt("x"), v.encrypt("x"), "nonce must differ");
        let mut bad = blob.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(v.decrypt(&bad).is_err());
        assert!(Vault::from_base64(&STANDARD.encode([1u8; 16])).is_err());
    }

    #[test]
    fn hmac_sign_verify() {
        let sig = sign("k", 1000, b"{}");
        assert!(verify("k", 1000, 1100, b"{}", &sig, 300));
        assert!(!verify("k", 1000, 1100, b"{ }", &sig, 300), "body tamper");
        assert!(!verify("other", 1000, 1100, b"{}", &sig, 300), "wrong key");
        assert!(!verify("k", 1000, 2000, b"{}", &sig, 300), "stale");
    }
}
