//! Meshes for the app and the website: reads OBJ files of SolidCraft and writes packed glTF.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::frame::{Bounds, V3};
use super::solidcraft::{SolidCraft, set};
use crate::Error;

/// Every corner of three belongs to a triangle.
#[derive(Debug, Clone, Default)]
pub struct Shape {
    pub points: Vec<V3>,
    pub normals: Vec<V3>,
    pub corners: Vec<u32>,
}

impl Shape {
    pub fn bounds(&self) -> Bounds {
        Bounds::of(&self.points)
    }

    pub fn middle(&self) -> V3 {
        self.bounds().middle()
    }

    pub fn add(&mut self, other: &Self) -> Result<(), Error> {
        let first = u32::try_from(self.points.len())?;
        self.points.extend(&other.points);
        self.normals.extend(&other.normals);
        self.corners.extend(other.corners.iter().map(|c| c + first));
        Ok(())
    }

    /// Takes the triangles out whose three points are all wanted.
    pub fn split(&self, wanted: &[bool]) -> Result<Split, Error> {
        let (mut yes, mut no) = (Self::default(), Self::default());
        let mut places = [HashMap::new(), HashMap::new()];
        for triangle in self.corners.as_chunks::<3>().0 {
            let all = triangle
                .iter()
                .all(|c| wanted.get(*c as usize) == Some(&true));
            let (to, places) = if all {
                (&mut yes, &mut places[0])
            } else {
                (&mut no, &mut places[1])
            };
            for corner in triangle {
                let next = u32::try_from(to.points.len())?;
                let place = *places.entry(*corner).or_insert(next);
                if place == next {
                    let from = *corner as usize;
                    let known = self.points.get(from).zip(self.normals.get(from));
                    let (point, normal) = known.ok_or("a corner without its point")?;
                    to.points.push(*point);
                    to.normals.push(*normal);
                }
                to.corners.push(place);
            }
        }
        Ok(Split {
            wanted: yes,
            rest: no,
        })
    }
}

pub struct Split {
    pub wanted: Shape,
    pub rest: Shape,
}

pub struct Body {
    pub name: String,
    pub shape: Shape,
}

/// A point or a direction of an OBJ file.
fn numbers(line: &str) -> Result<V3, Error> {
    let all = line
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<Vec<f64>, _>>()?;
    let [x, y, z] = all[..] else {
        return Err(format!("a point without three numbers: {line}").into());
    };
    Ok([x, y, z])
}

/// The bodies of an OBJ file. Two faces that share a point keep their own normals there.
pub fn read(text: &str) -> Result<Vec<Body>, Error> {
    let (mut points, mut normals) = (vec![], vec![]);
    let mut out: Vec<Body> = vec![];
    let mut known = HashMap::new();
    for line in text.lines() {
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        match key {
            "v" => points.push(numbers(rest)?),
            "vn" => normals.push(numbers(rest)?),
            "o" => {
                out.push(Body {
                    name: rest.trim().to_owned(),
                    shape: Shape::default(),
                });
                known.clear();
            }
            "f" => {
                let shape = &mut out.last_mut().ok_or("a face without a body")?.shape;
                let corners: Vec<_> = rest.split_whitespace().collect();
                if corners.len() != 3 {
                    return Err(format!("not a triangle: {line}").into());
                }
                for corner in corners {
                    let place = if let Some(place) = known.get(corner) {
                        *place
                    } else {
                        let (p, n) = corner.split_once("//").ok_or("a corner without a normal")?;
                        let find = |all: &[V3], i: &str| -> Result<V3, Error> {
                            let i = i.parse::<usize>()?.checked_sub(1).ok_or("counted from 1")?;
                            Ok(*all.get(i).ok_or("no such point")?)
                        };
                        let place = u32::try_from(shape.points.len())?;
                        shape.points.push(find(&points, p)?);
                        shape.normals.push(find(&normals, n)?);
                        known.insert(corner, place);
                        place
                    };
                    shape.corners.push(place);
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Writes bodies as OBJ files of 50 each. `chord`: how far a chord may lie beside its arc, mm.
pub fn export(
    sc: &mut SolidCraft,
    folder: &Path,
    name: &str,
    bodies: &[String],
    chord: f64,
) -> Result<Vec<PathBuf>, Error> {
    let mut out = vec![];
    for (i, some) in bodies.chunks(50).enumerate() {
        let path = folder.join(format!("{name}-{i}.obj"));
        sc.run(
            "file.export",
            json!({"path": path, "bodies": some, "chord": chord, "curved_faces": "chord", "flat_faces": "compact"}),
        )?;
        out.push(path);
    }
    Ok(out)
}

/// An empty folder for the working files.
pub fn empty(folder: &Path) -> Result<(), Error> {
    if folder.exists() {
        std::fs::remove_dir_all(folder)?;
    }
    Ok(std::fs::create_dir_all(folder)?)
}

/// glTF has linear colours, SolidCraft the bytes of the screen.
pub fn linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The data of a glTF file while it grows.
#[derive(Default)]
pub struct Data {
    blob: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

/// The type of one number, by its number in glTF.
#[derive(Clone, Copy)]
pub enum Number {
    Signed8 = 5120,
    Unsigned16 = 5123,
    Unsigned32 = 5125,
    Float = 5126,
}

/// What a list of numbers is for.
pub enum Use {
    /// Three numbers for each point.
    Points,
    /// The number of a point.
    Corners,
}

/// Entries of one kind for the file.
pub struct Entries<'a> {
    pub bytes: &'a [u8],
    pub count: usize,
    pub number: Number,
    pub used_as: Use,
    /// Bytes from one entry to the next, when there is room between them.
    pub stride: Option<u32>,
    /// What glTF wants to know besides.
    pub more: Value,
}

impl Data {
    /// Returns the number of the entries in the file.
    pub fn put(&mut self, entries: Entries) -> usize {
        let Entries {
            bytes,
            count,
            number,
            used_as,
            stride,
            more,
        } = entries;
        let (target, kind) = match used_as {
            Use::Points => (34962, "VEC3"),
            Use::Corners => (34963, "SCALAR"),
        };
        self.blob.resize(self.blob.len().next_multiple_of(4), 0);
        let mut view = json!({"buffer": 0, "byteOffset": self.blob.len(), "byteLength": bytes.len(), "target": target});
        if let Some(stride) = stride {
            set(&mut view, "byteStride", json!(stride));
        }
        self.blob.extend(bytes);
        let mut accessor = json!({"bufferView": self.views.len(), "componentType": number as u32, "count": count, "type": kind});
        if let (Some(all), Value::Object(more)) = (accessor.as_object_mut(), more) {
            all.extend(more);
        }
        self.views.push(view);
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    pub fn triangles(&self) -> u64 {
        let indices = self.accessors.iter().filter(|a| a["type"] == "SCALAR");
        indices.filter_map(|a| a["count"].as_u64()).sum::<u64>() / 3
    }

    /// The packed file. `tree`: everything but the data.
    pub fn finish(mut self, mut tree: Map<String, Value>) -> Result<Vec<u8>, Error> {
        self.blob.resize(self.blob.len().next_multiple_of(4), 0);
        tree.insert("accessors".into(), json!(self.accessors));
        tree.insert("bufferViews".into(), json!(self.views));
        tree.insert("buffers".into(), json!([{"byteLength": self.blob.len()}]));
        let mut head = serde_json::to_vec(&tree)?;
        head.resize(head.len().next_multiple_of(4), b' ');
        let length = |bytes: &[u8]| u32::try_from(bytes.len()).map(u32::to_le_bytes);
        let mut file = b"glTF".to_vec();
        file.extend(2u32.to_le_bytes());
        file.extend(u32::try_from(28 + head.len() + self.blob.len())?.to_le_bytes());
        for (kind, chunk) in [(b"JSON", &head), (b"BIN\0", &self.blob)] {
            file.extend(length(chunk)?);
            file.extend(kind);
            file.extend(chunk);
        }
        // Without a date: the same model gives the same file.
        let mut packed = flate2::write::GzEncoder::new(vec![], flate2::Compression::best());
        packed.write_all(&file)?;
        Ok(packed.finish()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = "# x\no A\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\nvn 0 0 2\nf 1//1 2//1 3//1\nf 1//2 3//1 2//1\n\
                       o B b (2)\nv 5 0 0\nv 6 0 0\nv 5 1 3\nvn 1 0 0\nf 4//3 5//3 6//3\n";

    #[test]
    fn bodies_keep_their_points_and_normals_apart() {
        let all = read(TWO).unwrap();
        assert_eq!(all[1].name, "B b (2)");
        // The first point has two normals.
        let first = &all[0].shape;
        assert_eq!((first.points.len(), first.corners.len()), (4, 6));
        let bounds = Bounds {
            low: [5.0, 0.0, 0.0],
            high: [6.0, 1.0, 3.0],
        };
        assert_eq!(all[1].shape.bounds(), bounds);
        assert!(read("o A\nf 1//1 2//1 3//1\n").is_err());
        let mut both = first.clone();
        both.add(&all[1].shape).unwrap();
        let parts = both
            .split(&[false, false, false, false, true, true, true])
            .unwrap();
        let (wanted, rest) = (parts.wanted, parts.rest);
        assert_eq!((wanted.points.len(), rest.points.len()), (3, 4));
        assert_eq!(wanted.corners, [0, 1, 2]);
    }
}
