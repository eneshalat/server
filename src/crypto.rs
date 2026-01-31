use aes::Aes256;
use block_padding::Pkcs7;
use cbc::{
    cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit},
    Decryptor, Encryptor,
};
use rand::Rng;

type Aes256CbcEnc = Encryptor<Aes256>;
type Aes256CbcDec = Decryptor<Aes256>;

pub struct EncryptionResult {
    pub encrypted_data: Vec<u8>, // Encrypted content + IV appended
    pub key_hex: String,
}

pub fn encrypt_content(content: &str) -> Result<EncryptionResult, String> {
    // Generate random key and IV
    let mut rng = rand::thread_rng();
    let key: [u8; 32] = rng.gen();
    let iv: [u8; 16] = rng.gen();

    // Convert content to bytes
    let plaintext = content.as_bytes();

    // Calculate padded length
    let block_size = 16;
    let padding_len = block_size - (plaintext.len() % block_size);
    let total_len = plaintext.len() + padding_len;

    // Create buffer with padding
    let mut buffer = vec![0u8; total_len];
    buffer[..plaintext.len()].copy_from_slice(plaintext);

    // Apply PKCS7 padding
    for i in plaintext.len()..total_len {
        buffer[i] = padding_len as u8;
    }

    // Encrypt
    let key_array = &key.into();
    let iv_array = &iv.into();
    let encryptor = Aes256CbcEnc::new(key_array, iv_array);
    let encrypted = encryptor
        .encrypt_padded_mut::<Pkcs7>(&mut buffer, plaintext.len())
        .map_err(|e| format!("Encryption failed: {:?}", e))?;

    // Append IV to encrypted data
    let mut result = encrypted.to_vec();
    result.extend_from_slice(&iv);

    Ok(EncryptionResult {
        encrypted_data: result,
        key_hex: hex::encode(key),
    })
}

pub fn decrypt_content(encrypted_data: &[u8], key_hex: &str) -> Result<String, String> {
    // Extract IV (last 16 bytes)
    if encrypted_data.len() < 16 {
        return Err("Invalid encrypted data: too short".to_string());
    }

    let iv = &encrypted_data[encrypted_data.len() - 16..];
    let ciphertext = &encrypted_data[..encrypted_data.len() - 16];

    // Parse key from hex
    let key = hex::decode(key_hex).map_err(|e| format!("Invalid key hex: {}", e))?;

    if key.len() != 32 {
        return Err("Invalid key length: expected 32 bytes".to_string());
    }

    // Create key and IV arrays
    let key_array: [u8; 32] = key.try_into().unwrap();
    let iv_array: [u8; 16] = iv.try_into().map_err(|_| "Invalid IV length".to_string())?;

    // Decrypt
    let key_ref = &key_array.into();
    let iv_ref = &iv_array.into();
    let decryptor = Aes256CbcDec::new(key_ref, iv_ref);

    let mut buffer = ciphertext.to_vec();
    let decrypted = decryptor
        .decrypt_padded_mut::<Pkcs7>(&mut buffer)
        .map_err(|e| format!("Decryption failed: {:?}", e))?;

    String::from_utf8(decrypted.to_vec()).map_err(|e| format!("UTF-8 conversion failed: {}", e))
}
