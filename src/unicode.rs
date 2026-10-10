//! Internal Unicode foundation, not the public Skadi Text/Symbol API yet.

use std::ops::Range;

const CHECKPOINT_STRIDE: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct UnicodeScalar(char);

impl UnicodeScalar {
    pub(crate) fn from_code(code: u32) -> Option<Self> {
        char::from_u32(code).map(Self)
    }

    pub(crate) fn code(self) -> u32 {
        self.0 as u32
    }

    pub(crate) fn encode(self, buffer: &mut [u8; 4]) -> usize {
        self.0.encode_utf8(buffer).len()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MetadataError {
    InvalidUtf8 { valid_up_to: usize },
    LengthLimit,
    AllocationFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BoundsError {
    pub index: i128,
    pub scalar_count: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ScalarLiteralError {
    InvalidEscape,
    InvalidUtf8,
    ScalarCount(usize),
}

// Parse the C-compatible string escapes currently carried by LiteralString.
// Literal conversion is compile-time only; Text values are never coerced here.
pub(crate) fn scalar_literal(raw: &str) -> Result<UnicodeScalar, ScalarLiteralError> {
    let bytes = text_literal(raw)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| ScalarLiteralError::InvalidUtf8)?;
    let count = text.chars().count();
    if count != 1 {
        return Err(ScalarLiteralError::ScalarCount(count));
    }
    Ok(UnicodeScalar(text.chars().next().unwrap()))
}

pub(crate) fn text_literal(raw: &str) -> Result<Vec<u8>, ScalarLiteralError> {
    let bytes = byte_literal(raw)?;
    std::str::from_utf8(&bytes).map_err(|_| ScalarLiteralError::InvalidUtf8)?;
    Ok(bytes)
}

pub(crate) fn byte_literal(raw: &str) -> Result<Vec<u8>, ScalarLiteralError> {
    let body = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or(ScalarLiteralError::InvalidEscape)?;
    let mut bytes = Vec::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(cp) = chars.next() {
        if cp != '\\' {
            let mut buffer = [0; 4];
            bytes.extend_from_slice(cp.encode_utf8(&mut buffer).as_bytes());
            continue;
        }
        let escaped = chars.next().ok_or(ScalarLiteralError::InvalidEscape)?;
        let simple = match escaped {
            'a' => Some(7),
            'b' => Some(8),
            't' => Some(9),
            'n' => Some(10),
            'v' => Some(11),
            'f' => Some(12),
            'r' => Some(13),
            '\\' => Some(92),
            '\'' => Some(39),
            '"' => Some(34),
            '?' => Some(63),
            _ => None,
        };
        if let Some(byte) = simple {
            bytes.push(byte);
            continue;
        }
        let (radix, limit, mut value, mut digits) = match escaped {
            '0'..='7' => (8, 3, escaped.to_digit(8).unwrap(), 1),
            'x' => (16, usize::MAX, 0, 0),
            'u' => (16, 4, 0, 0),
            'U' => (16, 8, 0, 0),
            _ => return Err(ScalarLiteralError::InvalidEscape),
        };
        while digits < limit {
            let Some(digit) = chars.peek().and_then(|cp| cp.to_digit(radix)) else {
                break;
            };
            value = value
                .checked_mul(radix)
                .and_then(|v| v.checked_add(digit))
                .ok_or(ScalarLiteralError::InvalidEscape)?;
            chars.next();
            digits += 1;
        }
        if digits == 0 || (matches!(escaped, 'u' | 'U') && digits != limit) {
            return Err(ScalarLiteralError::InvalidEscape);
        }
        if matches!(escaped, 'u' | 'U') {
            let scalar = UnicodeScalar::from_code(value).ok_or(ScalarLiteralError::InvalidUtf8)?;
            let mut buffer = [0; 4];
            let n = scalar.encode(&mut buffer);
            bytes.extend_from_slice(&buffer[..n]);
        } else {
            bytes.push(u8::try_from(value).map_err(|_| ScalarLiteralError::InvalidEscape)?);
        }
    }
    Ok(bytes)
}

#[derive(Debug)]
pub(crate) struct ValidatedText<'a> {
    text: &'a str,
    scalar_count: usize,
    ascii: bool,
    checkpoints: Vec<usize>,
}

#[derive(Debug)]
struct Located {
    scalar: UnicodeScalar,
    decoded: usize,
}

impl<'a> ValidatedText<'a> {
    pub(crate) fn new(bytes: &'a [u8], max_bytes: usize) -> Result<Self, MetadataError> {
        if bytes.len() > max_bytes {
            return Err(MetadataError::LengthLimit);
        }
        let text = std::str::from_utf8(bytes).map_err(|error| MetadataError::InvalidUtf8 {
            valid_up_to: error.valid_up_to(),
        })?;
        let ascii = text.is_ascii();
        let scalar_count = if ascii {
            text.len()
        } else {
            text.chars().count()
        };
        let index_count = if ascii || scalar_count <= CHECKPOINT_STRIDE {
            0
        } else {
            (scalar_count - 1) / CHECKPOINT_STRIDE
        };
        let mut checkpoints = Vec::new();
        checkpoints
            .try_reserve_exact(index_count)
            .map_err(|_| MetadataError::AllocationFailed)?;
        if index_count > 0 {
            for (i, (offset, _)) in text.char_indices().enumerate() {
                if i > 0 && i % CHECKPOINT_STRIDE == 0 {
                    checkpoints.push(offset);
                }
            }
        }
        Ok(Self {
            text,
            scalar_count,
            ascii,
            checkpoints,
        })
    }

    pub(crate) fn byte_len(&self) -> usize {
        self.text.len()
    }
    pub(crate) fn len(&self) -> usize {
        self.scalar_count
    }
    pub(crate) fn is_ascii(&self) -> bool {
        self.ascii
    }
    pub(crate) fn checkpoints(&self) -> &[usize] {
        &self.checkpoints
    }

    fn checked_index(&self, index: i128) -> Result<usize, BoundsError> {
        usize::try_from(index)
            .ok()
            .filter(|&index| index < self.scalar_count)
            .ok_or(BoundsError {
                index,
                scalar_count: self.scalar_count,
            })
    }

    fn locate(&self, index: usize) -> Located {
        if self.ascii {
            return Located {
                scalar: UnicodeScalar(char::from(self.text.as_bytes()[index])),
                decoded: 0,
            };
        }
        let block = index / CHECKPOINT_STRIDE;
        let start = if block == 0 {
            0
        } else {
            self.checkpoints[block - 1]
        };
        let skip = index % CHECKPOINT_STRIDE;
        let scalar = self.text[start..].chars().nth(skip).unwrap();
        Located {
            scalar: UnicodeScalar(scalar),
            decoded: skip + 1,
        }
    }

    pub(crate) fn at(&self, index: i128) -> Result<UnicodeScalar, BoundsError> {
        Ok(self.locate(self.checked_index(index)?).scalar)
    }

    pub(crate) fn symbols(&self) -> impl Iterator<Item = UnicodeScalar> + '_ {
        self.text.chars().map(UnicodeScalar)
    }

    pub(crate) fn slice_span(&self, start: i128, end: i128) -> Range<usize> {
        let clamp = |index| {
            usize::try_from(index)
                .unwrap_or(if index < 0 { 0 } else { usize::MAX })
                .min(self.scalar_count)
        };
        let start = clamp(start);
        let end = clamp(end).max(start);
        if self.ascii {
            return start..end;
        }
        let byte_start = if start == self.scalar_count {
            self.byte_len()
        } else {
            let block = start / CHECKPOINT_STRIDE;
            let base = if block == 0 {
                0
            } else {
                self.checkpoints[block - 1]
            };
            base + self.text[base..]
                .chars()
                .take(start % CHECKPOINT_STRIDE)
                .map(char::len_utf8)
                .sum::<usize>()
        };
        let bytes = self.text[byte_start..]
            .chars()
            .take(end - start)
            .map(char::len_utf8)
            .sum::<usize>();
        byte_start..byte_start + bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contextual_scalar_literals_decode_escapes_before_counting() {
        for (literal, expected) in [
            ("\"\u{42f}\"", 0x42f),
            (r#""\u042f""#, 0x42f),
            (r#""\U00010348""#, 0x10348),
            (r#""\xD0\xAF""#, 0x42f),
            (r#""\303\251""#, 0xe9),
            (r#""\0""#, 0),
            (r#""\n""#, 10),
            (r#""\\""#, 92),
        ] {
            assert_eq!(scalar_literal(literal).unwrap().code(), expected);
        }
        for literal in [
            r#""""#,
            r#""ab""#,
            r#""e\u0301""#,
            r#""\uD800""#,
            r#""\U00110000""#,
            r#""\x80""#,
            r#""\x100""#,
            r#""\q""#,
            r#""\u12""#,
        ] {
            assert!(scalar_literal(literal).is_err(), "{literal}");
        }
    }

    #[test]
    fn scalar_domain_and_encoding_match_rust_chars() {
        assert_eq!(std::mem::size_of::<UnicodeScalar>(), 4);
        for code in 0..=0x110000 {
            let scalar = UnicodeScalar::from_code(code);
            let expected = char::from_u32(code);
            assert_eq!(
                scalar.map(UnicodeScalar::code),
                expected.map(|cp| cp as u32)
            );
            if let Some(scalar) = scalar {
                let mut buffer = [0; 4];
                let length = scalar.encode(&mut buffer);
                assert_eq!(
                    std::str::from_utf8(&buffer[..length])
                        .unwrap()
                        .chars()
                        .next(),
                    expected
                );
            }
        }
        assert!(UnicodeScalar::from_code(u32::MAX).is_none());
    }

    #[test]
    fn invalid_utf8_reports_the_start_of_the_bad_sequence() {
        let cases: &[&[u8]] = &[
            &[0x80],
            &[0xc0, 0x80],
            &[0xe0, 0x80, 0x80],
            &[0xed, 0xa0, 0x80],
            &[0xf4, 0x90, 0x80, 0x80],
            &[0xf5, 0x80, 0x80, 0x80],
            &[0xe2, 0x82],
            &[0xc2, 0x41],
        ];
        for bytes in cases {
            assert!(matches!(
                ValidatedText::new(bytes, usize::MAX),
                Err(MetadataError::InvalidUtf8 { valid_up_to: 0 })
            ));
            let mut prefixed = b"ok".to_vec();
            prefixed.extend_from_slice(bytes);
            assert!(matches!(
                ValidatedText::new(&prefixed, usize::MAX),
                Err(MetadataError::InvalidUtf8 { valid_up_to: 2 })
            ));
        }
        assert!(matches!(
            ValidatedText::new(b"abc", 2),
            Err(MetadataError::LengthLimit)
        ));
    }

    #[test]
    fn metadata_index_and_iteration_cover_widths_and_checkpoint_edges() {
        for pattern in [
            "a",
            "\u{e9}",
            "\u{42f}",
            "\u{4e2d}",
            "\u{10348}",
            "a\0\u{301}\u{1f680}",
        ] {
            for count in [0, 1, 63, 64, 65, 127, 128, 129, 4096] {
                let source: String = pattern.chars().cycle().take(count).collect();
                let text = ValidatedText::new(source.as_bytes(), usize::MAX).unwrap();
                assert_eq!(text.len(), count);
                assert_eq!(text.byte_len(), source.len());
                assert_eq!(text.is_ascii(), source.is_ascii());
                let expected_checkpoints: Vec<_> = if source.is_ascii() {
                    Vec::new()
                } else {
                    source
                        .char_indices()
                        .enumerate()
                        .filter(|(i, _)| *i > 0 && *i % 64 == 0)
                        .map(|(_, (offset, _))| offset)
                        .collect()
                };
                assert_eq!(text.checkpoints(), expected_checkpoints);
                if expected_checkpoints.is_empty() {
                    assert_eq!(text.checkpoints.capacity(), 0);
                }
                assert_eq!(
                    text.symbols().map(UnicodeScalar::code).collect::<Vec<_>>(),
                    source.chars().map(|cp| cp as u32).collect::<Vec<_>>()
                );
                for (i, cp) in source.chars().enumerate() {
                    assert_eq!(text.at(i as i128).unwrap().code(), cp as u32);
                    assert!(text.locate(i).decoded <= CHECKPOINT_STRIDE);
                }
                for index in [-1, i128::MIN, count as i128, u64::MAX as i128, i128::MAX] {
                    assert_eq!(
                        text.at(index),
                        Err(BoundsError {
                            index,
                            scalar_count: count
                        })
                    );
                }
            }
        }
    }

    #[test]
    fn nul_is_data_not_a_bounds_sentinel() {
        let text = ValidatedText::new(b"a\0b", 3).unwrap();
        assert_eq!(text.len(), 3);
        assert_eq!(text.at(1).unwrap().code(), 0);
        assert!(text.at(3).is_err());
    }

    #[test]
    fn normalized_slice_matches_scalar_oracle_without_split_sequences() {
        let source = "a\u{42f}\0\u{4e2d}\u{10348}e\u{301}";
        let text = ValidatedText::new(source.as_bytes(), usize::MAX).unwrap();
        for start in [-10, 0, 1, 3, 7, 99, i128::MIN, i128::MAX] {
            for end in [-10, 0, 2, 5, 7, 99, i128::MIN, i128::MAX] {
                let a = start.clamp(0, text.len() as i128) as usize;
                let b = end.clamp(a as i128, text.len() as i128) as usize;
                let oracle: String = source.chars().skip(a).take(b - a).collect();
                assert_eq!(&source[text.slice_span(start, end)], oracle);
            }
        }
    }

    #[test]
    fn slices_cross_sparse_checkpoints_without_a_prefix_rescan() {
        for count in [63, 64, 65, 127, 128, 129, 4096] {
            let source: String = "a\u{42f}\0\u{10348}".chars().cycle().take(count).collect();
            let text = ValidatedText::new(source.as_bytes(), usize::MAX).unwrap();
            for start in [0, 1, 62, 63, 64, 65, 126, 127, 128, 129, 4095, count] {
                for end in [start, start + 1, start + 3, count] {
                    let a = start.min(count);
                    let b = end.min(count).max(a);
                    let oracle: String = source.chars().skip(a).take(b - a).collect();
                    assert_eq!(&source[text.slice_span(start as i128, end as i128)], oracle);
                }
            }
        }
    }
}
