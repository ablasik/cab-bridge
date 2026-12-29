//! The JSON part of a model file.
//! Layout: registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#binary-gltf-layout

use zerocopy::little_endian::U32;
use zerocopy::{FromBytes, Immutable, KnownLayout, Unaligned};

use crate::SceneError;

/// The start of the file with the header of its first chunk, which is always the JSON.
#[derive(FromBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
struct Header {
    magic: [u8; 4],
    version: U32,
    length: U32,
    json_length: U32,
    json_kind: [u8; 4],
}

/// # Errors
///
/// Fails when the bytes are not a whole binary glTF 2.0 or its description is no JSON.
pub fn json(glb: &[u8]) -> Result<serde_json::Value, SceneError> {
    // The only fault there can be: fewer bytes than a header.
    let Ok((header, rest)) = Header::ref_from_prefix(glb) else {
        return Err(SceneError::Cut);
    };
    if (&header.magic, header.version.get(), &header.json_kind) != (b"glTF", 2, b"JSON") {
        return Err(SceneError::Foreign);
    }
    if usize::try_from(header.length.get()).ok() != Some(glb.len()) {
        return Err(SceneError::Cut);
    }
    // A length that does not fit a usize is longer than any model.
    let Ok(length) = usize::try_from(header.json_length.get()) else {
        return Err(SceneError::Cut);
    };
    let json = rest.get(..length).ok_or(SceneError::Cut)?;
    serde_json::from_slice(json).map_err(SceneError::Description)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(json: &str) -> Vec<u8> {
        let length = |n: usize| u32::try_from(n).unwrap().to_le_bytes();
        let parts: [&[u8]; 6] = [
            b"glTF",
            &2u32.to_le_bytes(),
            &length(20 + json.len()),
            &length(json.len()),
            b"JSON",
            json.as_bytes(),
        ];
        parts.concat()
    }

    #[test]
    fn the_json_is_found_and_a_damaged_file_is_refused() {
        let good = file(r#"{"scene":0} "#);
        assert_eq!(json(&good).unwrap()["scene"], 0);
        for end in 0..good.len() {
            assert!(json(&good[..end]).is_err(), "cut at {end}");
        }
        let mut other = good;
        other[0] = b'x';
        assert!(matches!(json(&other), Err(SceneError::Foreign)));
    }
}
