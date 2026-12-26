//! Bounded LEB128 helpers for compact restart-state encoding.

pub(crate) fn encode_u32(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

pub(crate) fn decode_u32(bytes: &[u8], position: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    let mut shift = 0u32;
    loop {
        let byte = *bytes.get(*position)?;
        *position += 1;
        if shift == 28 && byte > 0x0f {
            return None;
        }
        value |= u32::from(byte & 0x7f).checked_shl(shift)?;
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift = shift.checked_add(7)?;
        if shift > 28 {
            return None;
        }
    }
}

pub(crate) fn encode_i32(out: &mut Vec<u8>, value: i32) {
    let zigzag = ((value as u32) << 1) ^ ((value >> 31) as u32);
    encode_u32(out, zigzag);
}

pub(crate) fn decode_i32(bytes: &[u8], position: &mut usize) -> Option<i32> {
    let zigzag = decode_u32(bytes, position)?;
    Some(((zigzag >> 1) as i32) ^ (-((zigzag & 1) as i32)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_bounded_values_and_rejects_truncation() {
        for value in [0, 1, 127, 128, 16_383, 16_384, u32::MAX] {
            let mut bytes = Vec::new();
            encode_u32(&mut bytes, value);
            let mut position = 0;
            assert_eq!(decode_u32(&bytes, &mut position), Some(value));
            assert_eq!(position, bytes.len());
            bytes.pop();
            let mut position = 0;
            if value >= 128 {
                assert_eq!(decode_u32(&bytes, &mut position), None);
            }
        }
        for value in [0, -1, 1, i32::MIN, i32::MAX] {
            let mut bytes = Vec::new();
            encode_i32(&mut bytes, value);
            let mut position = 0;
            assert_eq!(decode_i32(&bytes, &mut position), Some(value));
            assert_eq!(position, bytes.len());
        }
    }
}
