//! Pictures of the desk for the documents, in hardware/platform/review/.

use regex_lite::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::frame::V3;
use super::input::{Desk, Inputs};
use super::solidcraft::{SolidCraft, field, platform, word};
use crate::{Done, Error};

/// Bytes from base64 with padding.
#[expect(
    clippy::cast_possible_truncation,
    reason = "takes the lowest byte on purpose"
)]
fn decode(text: &str) -> Result<Vec<u8>, Error> {
    let (mut out, mut bits, mut count) = (vec![], 0u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err("a picture that is not base64".into()),
        };
        bits = bits << 6 | u32::from(six);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    Ok(out)
}

fn shot(sc: &mut SolidCraft, name: &str, [w, h]: [u32; 2], camera: &Camera) -> Done {
    let content = sc.tool(
        "screenshot",
        json!({"source": "model", "camera": camera, "grid": false, "axes": false, "width": w, "height": h}),
    )?;
    let Some(picture) = content.iter().find(|c| c["type"] == "image") else {
        return Err(format!("{name}: {content:?}").into());
    };
    let folder = platform().join("review");
    std::fs::create_dir_all(&folder)?;
    std::fs::write(
        folder.join(format!("{name}.png")),
        decode(&word(&picture["data"]))?,
    )?;
    println!("review/{name}.png");
    Ok(())
}

/// pictures.json, in this order.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Where this schema lies, for the editor.
    #[serde(default, rename = "$schema")]
    _schema: String,
    size: [u32; 2],
    pictures: Vec<Picture>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Picture {
    name: String,
    camera: Camera,
    /// Bodies that are hidden: a regular expression.
    without: Option<String>,
}

/// Angles in radians.
#[derive(Deserialize, JsonSchema, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    target: V3,
    yaw: f64,
    pitch: f64,
    distance: f64,
}

pub fn draw(inputs: &Inputs) -> Done {
    let (file, desk): (File, Desk) = (inputs.read("pictures")?, inputs.read("desk")?);
    let mut sc = SolidCraft::open(&desk.model())?;
    let list: Value = serde_json::from_slice(&std::fs::read(platform().join("cad/bodies.json"))?)?;
    let names: Vec<String> = sc.bodies()?.into_iter().map(|b| b.0).collect();
    // Parts that are hidden in the window are shown here, the levers that are not in this desk stay hidden.
    let ours = |n: &&String| {
        let home = list.get(n.as_str()).and_then(|b| field(b, "in").as_str());
        home.is_some_and(|h| !h.starts_with(&desk.left_out)) && !n.starts_with(&desk.aids)
    };
    let shown: Vec<_> = names.iter().filter(ours).collect();
    let show = |sc: &mut SolidCraft, visible: bool, items: &[&String]| {
        sc.run(
            "browser.visibility",
            json!({"visible": visible, "items": items}),
        )
    };
    show(&mut sc, true, &shown)?;
    for picture in &file.pictures {
        let without = picture.without.as_deref().map(Regex::new).transpose()?;
        let hidden = |n: &&&String| without.as_ref().is_some_and(|w| w.is_match(n));
        let hidden: Vec<_> = shown.iter().filter(hidden).copied().collect();
        if !hidden.is_empty() {
            show(&mut sc, false, &hidden)?;
        }
        shot(&mut sc, &picture.name, file.size, &picture.camera)?;
        if !hidden.is_empty() {
            show(&mut sc, true, &hidden)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn base64_with_every_padding() {
        for (text, data) in [("", ""), ("Zg==", "f"), ("Zm8=", "fo"), ("Zm9v", "foo")] {
            assert_eq!(decode(text).unwrap(), data.as_bytes());
        }
        assert_eq!(decode("+/8=").unwrap(), [0xfb, 0xff]);
        assert!(decode("a b").is_err());
    }
}
