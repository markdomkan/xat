/// 0xRRGGBB, readable on light and dark backgrounds.
const PALETTE: [u32; 12] = [
    0xE342A3, 0x1F7AED, 0x219954, 0xE06B1A, 0x8F54E6, 0x0599A8, 0xD6333D, 0xB88705, 0x546BF5,
    0x6B991A, 0xED5973, 0x458CC7,
];

/// The colour of someone's name in groups, as 0xRRGGBB: always the same for the same person
/// (FNV-1a hash of `key`, their jid when known).
pub fn person_color(key: &str) -> u32 {
    let hash = key.bytes().fold(1_469_598_103_934_665_603_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(1_099_511_628_211)
    });
    PALETTE[(hash % PALETTE.len() as u64) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_keeps_their_color() {
        // The colours people already had when each app worked them out by itself.
        assert_eq!(person_color(""), 0xB88705);
        assert_eq!(person_color("34600000001@s.whatsapp.net"), 0x6B991A);
        assert_eq!(person_color("34600000002@s.whatsapp.net"), 0xD6333D);
    }
}
