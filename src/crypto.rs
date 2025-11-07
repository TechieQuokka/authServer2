use anyhow::{anyhow, Result};
use base64::{engine::general_purpose, Engine as _};
use rand::rngs::OsRng;
use rsa::{
    pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding},
    Pkcs1v15Encrypt, RsaPrivateKey, RsaPublicKey,
};

// RSA Module
pub mod rsa_crypto {
    use super::*;

    pub struct RsaKeyPair {
        pub private_key: RsaPrivateKey,
        pub public_key: RsaPublicKey,
    }

    pub fn generate_keypair(bits: usize) -> Result<RsaKeyPair> {
        let mut rng = OsRng;
        let private_key = RsaPrivateKey::new(&mut rng, bits)?;
        let public_key = RsaPublicKey::from(&private_key);

        Ok(RsaKeyPair {
            private_key,
            public_key,
        })
    }

    pub fn public_key_to_pem(public_key: &RsaPublicKey) -> Result<String> {
        let pem = public_key
            .to_public_key_pem(LineEnding::LF)
            .map_err(|e| anyhow!("Failed to encode public key: {}", e))?;
        Ok(pem)
    }

    pub fn decrypt_with_private_key(
        private_key: &RsaPrivateKey,
        encrypted_data: &[u8],
    ) -> Result<Vec<u8>> {
        let decrypted = private_key
            .decrypt(Pkcs1v15Encrypt, encrypted_data)
            .map_err(|e| anyhow!("RSA decryption failed: {}", e))?;
        Ok(decrypted)
    }
}

// AES Module
pub mod aes_crypto {
    use super::*;
    use aes_gcm::{
        aead::{Aead, KeyInit},
        Aes256Gcm, Nonce,
    };

    pub fn decrypt(key: &[u8], encrypted_data: &[u8]) -> Result<Vec<u8>> {
        if key.len() != 32 {
            return Err(anyhow!("AES key must be 32 bytes"));
        }

        if encrypted_data.len() < 12 {
            return Err(anyhow!("Encrypted data too short"));
        }

        // First 12 bytes are nonce, rest is ciphertext
        let (nonce_bytes, ciphertext) = encrypted_data.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);

        let cipher = Aes256Gcm::new_from_slice(key)
            .map_err(|e| anyhow!("Failed to create cipher: {}", e))?;

        let plaintext = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|e| anyhow!("AES decryption failed: {}", e))?;

        Ok(plaintext)
    }

    pub fn encrypt(key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>> {
        if key.len() != 32 {
            return Err(anyhow!("AES key must be 32 bytes"));
        }

        use aes_gcm::aead::OsRng;
        use rand::RngCore;

        let cipher = Aes256Gcm::new_from_slice(key)
            .map_err(|e| anyhow!("Failed to create cipher: {}", e))?;

        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|e| anyhow!("AES encryption failed: {}", e))?;

        // Prepend nonce to ciphertext
        let mut result = nonce_bytes.to_vec();
        result.extend_from_slice(&ciphertext);

        Ok(result)
    }
}

// Base64 utilities
pub fn decode_base64(encoded: &str) -> Result<Vec<u8>> {
    general_purpose::STANDARD
        .decode(encoded)
        .map_err(|e| anyhow!("Base64 decode error: {}", e))
}

pub fn encode_base64(data: &[u8]) -> String {
    general_purpose::STANDARD.encode(data)
}
