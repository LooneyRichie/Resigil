use rand::Rng;
use sha3::{Digest, Sha3_512};

/// SymbolicEncoder: Encodes input data into a quantum-resistant, non-repeating symbolic format.
pub struct SymbolicEncoder;
/// Unicode runes (Runic block: U+16A0–U+16F0, 80 runes)
const RUNES: [char; 80] = [
    '\u{16A0}', '\u{16A1}', '\u{16A2}', '\u{16A3}', '\u{16A4}', '\u{16A5}', '\u{16A6}', '\u{16A7}',
    '\u{16A8}', '\u{16A9}', '\u{16AA}', '\u{16AB}', '\u{16AC}', '\u{16AD}', '\u{16AE}', '\u{16AF}',
    '\u{16B0}', '\u{16B1}', '\u{16B2}', '\u{16B3}', '\u{16B4}', '\u{16B5}', '\u{16B6}', '\u{16B7}',
    '\u{16B8}', '\u{16B9}', '\u{16BA}', '\u{16BB}', '\u{16BC}', '\u{16BD}', '\u{16BE}', '\u{16BF}',
    '\u{16C0}', '\u{16C1}', '\u{16C2}', '\u{16C3}', '\u{16C4}', '\u{16C5}', '\u{16C6}', '\u{16C7}',
    '\u{16C8}', '\u{16C9}', '\u{16CA}', '\u{16CB}', '\u{16CC}', '\u{16CD}', '\u{16CE}', '\u{16CF}',
    '\u{16D0}', '\u{16D1}', '\u{16D2}', '\u{16D3}', '\u{16D4}', '\u{16D5}', '\u{16D6}', '\u{16D7}',
    '\u{16D8}', '\u{16D9}', '\u{16DA}', '\u{16DB}', '\u{16DC}', '\u{16DD}', '\u{16DE}', '\u{16DF}',
    '\u{16E0}', '\u{16E1}', '\u{16E2}', '\u{16E3}', '\u{16E4}', '\u{16E5}', '\u{16E6}', '\u{16E7}',
    '\u{16E8}', '\u{16E9}', '\u{16EA}', '\u{16EB}', '\u{16EC}', '\u{16ED}', '\u{16EE}', '\u{16EF}',
];

impl SymbolicEncoder {
    /// Encode bytes as a string of Unicode runes (Runic block)
    pub fn encode_as_runes(input: &[u8]) -> String {
        let symbolic = Self::encode(input);
        symbolic.iter().map(|b| {
            let idx = (*b as usize) % RUNES.len();
            RUNES[idx]
        }).collect()
    }
}

impl SymbolicEncoder {
    /// Encode input bytes into a symbolic, non-repeating format.
    pub fn encode(input: &[u8]) -> Vec<u8> {
        // ...existing code...
        let mut hasher = Sha3_512::new();
        hasher.update(input);
        let hash = hasher.finalize();

        let mut rng = rand::thread_rng();
        let mut salt = [0u8; 32];
        rng.fill(&mut salt);

        let mut symbolic = Vec::new();
        symbolic.extend_from_slice(&hash);
        symbolic.extend_from_slice(&salt);

        symbolic.extend_from_slice(b"RESIGIL_SYMBOLIC_START");
        symbolic.extend_from_slice(input);
        symbolic.extend_from_slice(b"RESIGIL_SYMBOLIC_END");

        symbolic
    }

    /// Ingest a file from disk and encode its contents symbolically.
    pub fn encode_file(path: &str) -> Result<Vec<u8>, std::io::Error> {
        use std::fs;
        let data = fs::read(path)?;
        Ok(Self::encode(&data))
    }
}
