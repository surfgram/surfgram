//! Optional signatures for callback payloads.

use crate::codec::check_len;
use crate::error::CallbackError;
use crate::CallbackData;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;

const SIGNATURE_MARKER: &str = ".sig.";

/// Produces and verifies a signature over the encoded callback payload.
pub trait Signer: Send + Sync {
    /// Returns the signature bytes for `data`.
    fn sign(&self, data: &[u8]) -> Vec<u8>;

    /// Checks a signature. The default implementation compares in constant time.
    fn verify(&self, data: &[u8], signature: &[u8]) -> bool {
        constant_time_eq(&self.sign(data), signature)
    }
}

/// Adds signatures on top of [`CallbackData`].
///
/// The trait is implemented for every callback type, so the methods are
/// available once it is in scope:
///
/// ```
/// use surfgram_callback_codec::{CallbackData, SignedCallbackData, HmacSha256};
///
/// #[derive(CallbackData, Debug, PartialEq)]
/// #[callback(prefix = "p", version = 1)]
/// struct Ping { id: u64 }
///
/// let signer = HmacSha256::new("secret");
/// let data = Ping { id: 7 }.encode_signed(&signer).expect("fits");
/// assert_eq!(Ping::decode_signed(&data, &signer).unwrap(), Ping { id: 7 });
/// ```
///
/// Signatures consume part of Telegram's 64-byte budget: an HMAC-SHA256 adds
/// 43 base64 characters plus the `.sig.` marker. Use short payloads or a
/// shorter custom [`Signer`].
pub trait SignedCallbackData: CallbackData {
    /// Encodes the value and appends an HMAC signature.
    fn encode_signed<S: Signer + ?Sized>(&self, signer: &S) -> Result<String, CallbackError> {
        let data = self.encode()?;
        let signature = signer.sign(data.as_bytes());
        let signed = format!(
            "{data}{SIGNATURE_MARKER}{}",
            URL_SAFE_NO_PAD.encode(signature)
        );
        check_len(&signed)?;
        Ok(signed)
    }

    /// Verifies the signature and decodes the value.
    fn decode_signed<S: Signer + ?Sized>(data: &str, signer: &S) -> Result<Self, CallbackError> {
        let (payload, signature) = data.rsplit_once(SIGNATURE_MARKER).ok_or_else(|| {
            CallbackError::malformed("signed callback data is missing the `.sig.` marker")
        })?;
        let signature = URL_SAFE_NO_PAD.decode(signature).map_err(|error| {
            CallbackError::malformed(format!("invalid signature encoding: {error}"))
        })?;
        if !signer.verify(payload.as_bytes(), &signature) {
            return Err(CallbackError::BadSignature);
        }
        Self::decode(payload)
    }
}

impl<T: CallbackData> SignedCallbackData for T {}

/// HMAC-SHA256, a common choice for protecting callback payloads.
#[derive(Clone)]
pub struct HmacSha256 {
    key: [u8; 64],
}

impl HmacSha256 {
    /// Creates a signer from a secret key of any length.
    pub fn new(key: impl AsRef<[u8]>) -> Self {
        let key = key.as_ref();
        let mut block = [0u8; 64];
        if key.len() > 64 {
            block[..32].copy_from_slice(&sha256(key));
        } else {
            block[..key.len()].copy_from_slice(key);
        }
        Self { key: block }
    }
}

impl Signer for HmacSha256 {
    fn sign(&self, data: &[u8]) -> Vec<u8> {
        let mut inner_pad = [0x36u8; 64];
        let mut outer_pad = [0x5cu8; 64];
        for index in 0..64 {
            inner_pad[index] ^= self.key[index];
            outer_pad[index] ^= self.key[index];
        }

        let mut inner = Vec::with_capacity(64 + data.len());
        inner.extend_from_slice(&inner_pad);
        inner.extend_from_slice(data);
        let inner = sha256(&inner);

        let mut outer = Vec::with_capacity(64 + inner.len());
        outer.extend_from_slice(&outer_pad);
        outer.extend_from_slice(&inner);
        sha256(&outer).to_vec()
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in left.iter().zip(right) {
        difference |= left ^ right;
    }
    difference == 0
}

/// SHA-256 (FIPS 180-4).
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in message.chunks_exact(64) {
        let mut words = [0u32; 64];
        for (index, word) in words.iter_mut().take(16).enumerate() {
            let start = index * 4;
            *word = u32::from_be_bytes([
                chunk[start],
                chunk[start + 1],
                chunk[start + 2],
                chunk[start + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = words[index - 15].rotate_right(7)
                ^ words[index - 15].rotate_right(18)
                ^ (words[index - 15] >> 3);
            let s1 = words[index - 2].rotate_right(17)
                ^ words[index - 2].rotate_right(19)
                ^ (words[index - 2] >> 10);
            words[index] = words[index - 16]
                .wrapping_add(s0)
                .wrapping_add(words[index - 7])
                .wrapping_add(s1);
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(words[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = [0u8; 32];
    for (index, word) in state.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hmac_sha256_rfc4231() {
        let signer = HmacSha256::new("Jefe");
        let signature = signer.sign(b"what do ya want for nothing?");
        assert_eq!(
            hex(&signature),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }
}
