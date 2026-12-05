//! Whisper's byte-level BPE, decode direction only (GPT-2 `bytes_to_unicode`).

use std::collections::HashMap;
use std::path::Path;

use crate::SpeechError;

/// id → raw bytes of every ordinary (non-special) token.
pub struct Vocab {
    bytes: Vec<Vec<u8>>,
}

/// GPT-2's printable stand-in for each byte, inverted: char → byte.
fn unicode_to_byte() -> HashMap<char, u8> {
    let printable = |b: u32| {
        (0x21..=0x7E).contains(&b) || (0xA1..=0xAC).contains(&b) || (0xAE..=0xFF).contains(&b)
    };
    let mut map = HashMap::with_capacity(256);
    let mut n = 0;
    for b in 0..=255u32 {
        let c = if printable(b) {
            b
        } else {
            n += 1;
            255 + n
        };
        if let Some(c) = char::from_u32(c) {
            map.insert(c, b as u8);
        }
    }
    map
}

impl Vocab {
    /// Reads `vocab.json` (token string → id).
    pub fn load(path: &Path) -> Result<Self, SpeechError> {
        let text = std::fs::read_to_string(path).map_err(|e| {
            SpeechError::Model(format!("não foi possível ler {} ({e}).", path.display()))
        })?;
        let map: HashMap<String, usize> = serde_json::from_str(&text)
            .map_err(|e| SpeechError::Model(format!("vocabulário inválido ({e}).")))?;
        Self::from_map(map)
    }

    fn from_map(map: HashMap<String, usize>) -> Result<Self, SpeechError> {
        let decode = unicode_to_byte();
        let len = map.values().max().map_or(0, |m| m + 1);
        let mut bytes = vec![Vec::new(); len];
        for (tok, id) in map {
            bytes[id] = tok
                .chars()
                .map(|c| decode.get(&c).copied())
                .collect::<Option<Vec<u8>>>()
                .ok_or_else(|| {
                    SpeechError::Model(format!("token fora do alfabeto de bytes: {tok:?}."))
                })?;
        }
        Ok(Self { bytes })
    }

    /// Text of `ids`; special tokens (ids past the vocabulary) are skipped and
    /// invalid UTF-8 (a character cut between windows) becomes U+FFFD.
    pub fn decode(&self, ids: &[u32]) -> String {
        let raw: Vec<u8> = ids
            .iter()
            .filter_map(|&i| self.bytes.get(i as usize))
            .flatten()
            .copied()
            .collect();
        String::from_utf8_lossy(&raw).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_byte_level_tokens_with_accents_and_spaces() {
        // "Ġ" is the stand-in for the space byte; "Ã©" are the two UTF-8 bytes of "é".
        let map = HashMap::from([
            ("Ġcora".to_string(), 0),
            ("Ã§".to_string(), 1),
            ("Ã£o".to_string(), 2),
            ("Ġcaf".to_string(), 3),
            ("Ã©".to_string(), 4),
        ]);
        let v = Vocab::from_map(map).unwrap();
        assert_eq!(v.decode(&[0, 1, 2, 3, 4]), " coração café");
        assert_eq!(v.decode(&[3, 50_257, 4]), " café", "special ids skipped");
    }

    #[test]
    fn byte_alphabet_is_a_bijection() {
        let m = unicode_to_byte();
        assert_eq!(m.len(), 256);
        assert_eq!(
            m.values().collect::<std::collections::HashSet<_>>().len(),
            256
        );
        assert_eq!(m[&'Ġ'], b' ');
        assert_eq!(m[&'a'], b'a');
    }
}
