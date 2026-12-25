/// 0xRRGGBB, readable on light and dark backgrounds.
const PALETTE: [u32; 12] = [
    0xE342A3, 0x1F7AED, 0x219954, 0xE06B1A, 0x8F54E6, 0x0599A8, 0xD6333D, 0xB88705, 0x546BF5,
    0x6B991A, 0xED5973, 0x458CC7,
];

/// The colour of someone's name in groups, as 0xRRGGBB: always the same for the same person
/// (FNV-1a hash of `key`, their id when known).
pub fn person_color(key: &str) -> u32 {
    let hash = key.bytes().fold(1_469_598_103_934_665_603_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(1_099_511_628_211)
    });
    PALETTE[(hash % PALETTE.len() as u64) as usize]
}

#[cfg(test)]
#[path = "../../tests/unit/domain/color.rs"]
mod tests;
