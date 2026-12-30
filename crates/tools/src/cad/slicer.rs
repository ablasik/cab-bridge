//! Slices a mesh with Bambu Studio for the Bambu Lab P1S and reads weight, time and warnings.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use regex_lite::Regex;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use zip::write::SimpleFileOptions;

use crate::{Done, Error};

/// Keys and values as Bambu Studio writes them.
pub type Settings = BTreeMap<String, String>;

/// The slicer and the profiles it uses.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    /// Bambu Studio itself.
    app: PathBuf,
    version: String,
    process: String,
    filament: String,
    printer: String,
    /// The plate.
    bed: String,
    /// Middle of the plate, mm.
    pub(super) middle: [f64; 2],
}

/// Triangles that share their corners.
pub struct Mesh {
    points: Vec<[f32; 3]>,
    faces: Vec<[usize; 3]>,
}

impl Mesh {
    /// A binary STL file.
    pub fn read(file: &Path) -> Result<Self, Error> {
        let data = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        Self::parse(&data).ok_or_else(|| format!("{}: not a binary STL", file.display()).into())
    }

    fn parse(data: &[u8]) -> Option<Self> {
        let (_, data) = data.split_at_checked(80)?;
        let (count, data) = data.split_first_chunk::<4>()?;
        let (triangles, rest) = data.as_chunks::<50>();
        let whole = u32::try_from(triangles.len()).ok()? == u32::from_le_bytes(*count);
        if !rest.is_empty() || !whole {
            return None;
        }
        let (mut points, mut known) = (vec![], HashMap::new());
        let mut faces = vec![];
        for triangle in triangles {
            let (corners, _) = triangle[12..48].as_chunks::<12>();
            let mut face = [0; 3];
            for (corner, place) in corners.iter().zip(&mut face) {
                let ([x, y, z], _) = corner.as_chunks::<4>() else {
                    return None;
                };
                // -0 and 0 are one place.
                let point = [x, y, z].map(|n| f32::from_le_bytes(*n) + 0.0);
                *place = *known.entry(point.map(f32::to_bits)).or_insert_with(|| {
                    points.push(point);
                    points.len() - 1
                });
            }
            faces.push(face);
        }
        Some(Self { points, faces })
    }

    /// Every edge belongs to exactly two triangles.
    pub fn is_closed(&self) -> bool {
        let mut edges: HashMap<[usize; 2], u32> = HashMap::new();
        for [a, b, c] in &self.faces {
            for (p, q) in [(a, b), (b, c), (c, a)] {
                *edges.entry([*p.min(q), *p.max(q)]).or_default() += 1;
            }
        }
        !edges.is_empty() && edges.values().all(|n| *n == 2)
    }
}

/// A system profile with everything it inherits.
fn profile(app: &Path, kind: &str, name: &str) -> Result<Map<String, Value>, Error> {
    let file = app.join(format!(
        "Contents/Resources/profiles/BBL/{kind}/{name}.json"
    ));
    let text = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut own: Map<String, Value> = serde_json::from_slice(&text)?;
    let mut all = match own.remove("inherits").as_ref().and_then(Value::as_str) {
        Some(parent) if !parent.is_empty() => profile(app, kind, parent)?,
        _ => Map::new(),
    };
    all.extend(own);
    Ok(all)
}

/// The inside of a mesh in the 3MF format.
fn shape(mesh: &Mesh) -> Result<String, Error> {
    let mut shape = String::new();
    for [x, y, z] in &mesh.points {
        write!(shape, r#"<vertex x="{x:.5}" y="{y:.5}" z="{z:.5}"/>"#)?;
    }
    shape += "</vertices><triangles>";
    for [a, b, c] in &mesh.faces {
        write!(shape, r#"<triangle v1="{a}" v2="{b}" v3="{c}"/>"#)?;
    }
    Ok(shape)
}

/// A project of Bambu Studio with one object.
fn project(with: &Profile, name: &str, mesh: &Mesh, changed: Settings) -> Result<Vec<u8>, Error> {
    let mut all = profile(&with.app, "process", &with.process)?;
    all.extend(profile(&with.app, "machine", &with.printer)?);
    all.extend(profile(&with.app, "filament", &with.filament)?);
    let keys: Vec<&str> = changed.keys().map(String::as_str).collect();
    let keys = keys.join(";");
    all.extend(changed.into_iter().map(|(k, v)| (k, json!(v))));
    for key in [
        "type",
        "name",
        "instantiation",
        "setting_id",
        "filament_id",
        "compatible_printers",
        "compatible_printers_condition",
    ] {
        all.shift_remove(key);
    }
    for (key, value) in [
        ("name", json!("project_settings")),
        ("from", json!("project")),
        ("version", json!(with.version)),
        ("print_settings_id", json!(with.process)),
        ("filament_settings_id", json!([with.filament])),
        ("printer_settings_id", json!(with.printer)),
        ("curr_bed_type", json!(with.bed)),
        ("filament_colour", json!(["#161616"])),
        ("filament_self_index", json!(["1"])),
        ("flush_volumes_matrix", json!(["0"])),
        ("flush_volumes_vector", json!(["140", "140"])),
        // Without this list the window puts the system profile back.
        ("different_settings_to_system", json!([keys, "", ""])),
    ] {
        all.insert(key.into(), value);
    }

    let shape = shape(mesh)?;
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
    let package = "http://schemas.openxmlformats.org/package/2006";
    let microsoft = "http://schemas.microsoft.com/3dmanufacturing";
    // The names of the parts are plain letters: nothing to escape.
    let files = [
        (
            "[Content_Types].xml",
            format!(
                r#"{xml}<Types xmlns="{package}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#
            ),
        ),
        (
            "_rels/.rels",
            format!(
                r#"{xml}<Relationships xmlns="{package}/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="{microsoft}/2013/01/3dmodel"/></Relationships>"#
            ),
        ),
        (
            "3D/3dmodel.model",
            format!(
                r#"{xml}<model unit="millimeter" xmlns="{microsoft}/core/2015/02"><metadata name="Application">BambuStudio-{}</metadata><resources><object id="1" type="model"><mesh><vertices>{shape}</triangles></mesh></object><object id="2" type="model"><components><component objectid="1"/></components></object></resources><build><item objectid="2"/></build></model>"#,
                with.version
            ),
        ),
        (
            "Metadata/model_settings.config",
            format!(
                r#"{xml}<config><object id="2"><metadata key="name" value="{name}"/><metadata key="extruder" value="1"/><part id="1" subtype="normal_part"><metadata key="name" value="{name}"/><metadata key="extruder" value="1"/></part></object></config>"#
            ),
        ),
        (
            "Metadata/project_settings.config",
            serde_json::to_string_pretty(&all)?,
        ),
    ];
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (file, text) in files {
        out.start_file(file, SimpleFileOptions::default())?;
        out.write_all(text.as_bytes())?;
    }
    Ok(out.finish()?.into_inner())
}

pub struct Sliced {
    pub grams: f64,
    /// Whole ones.
    pub minutes: u32,
    pub warnings: BTreeSet<String>,
}

fn clean(folder: &Path) -> Done {
    std::fs::create_dir_all(folder)?;
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "gcode") {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// Writes the project to `file` and slices it in the folder of the same name.
pub fn slice(
    with: &Profile,
    file: &Path,
    name: &str,
    mesh: &Mesh,
    settings: Settings,
) -> Result<Sliced, Error> {
    let folder = file.with_extension("");
    clean(&folder)?;
    std::fs::write(file, project(with, name, mesh, settings)?)?;
    let done = Command::new(with.app.join("Contents/MacOS/BambuStudio"))
        .args([
            "--arrange",
            "0",
            "--orient",
            "0",
            "--slice",
            "0",
            "--debug",
            "2",
            "--outputdir",
        ])
        .args([&folder, file])
        .current_dir(&folder) // it leaves a result.json where it runs
        .output()?;
    let log = String::from_utf8_lossy(&done.stdout) + String::from_utf8_lossy(&done.stderr);
    let end = || {
        log.chars()
            .rev()
            .take(500)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<String>()
    };
    let code = std::fs::read_to_string(folder.join("plate_1.gcode"))
        .map_err(|e| format!("{name} was not sliced, {e}: {}", end()))?;
    let Cost { grams, minutes } =
        cost(&code).ok_or_else(|| format!("{name}: no weight or time in the G-code"))?;
    let warning = Regex::new(r"found NON_CRITICAL slicing warnings: ([^\n]+)")?;
    let object = format!("It seems object {name} has ");
    let warnings = warning
        .captures_iter(&log)
        .map(|w| w[1].replace(&object, ""))
        .collect();
    Ok(Sliced {
        grams,
        minutes,
        warnings,
    })
}

/// What a print takes, from the header of its G-code.
#[derive(Debug, PartialEq)]
struct Cost {
    grams: f64,
    /// Whole ones.
    minutes: u32,
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the minutes of a print"
)]
fn cost(code: &str) -> Option<Cost> {
    let after = |key: &str| {
        let (_, rest) = code.split_once(key)?;
        Some(rest.split([';', '\n']).next().unwrap_or(rest).trim())
    };
    let weights = after("total filament weight [g] :")?.split(',');
    let grams = weights
        .map(|w| w.trim().parse::<f64>())
        .sum::<Result<f64, _>>()
        .ok()?;
    let mut minutes = 0.0;
    for part in after("model printing time:")?.split_whitespace() {
        let (number, unit) = part.split_at_checked(part.len() - 1)?;
        let each = match unit {
            "d" => 1440.0,
            "h" => 60.0,
            "m" => 1.0,
            "s" => 1.0 / 60.0,
            _ => return None,
        };
        minutes += number.parse::<f64>().ok()? * each;
    }
    Some(Cost {
        grams: crate::boards::round(grams, 1),
        minutes: minutes.round() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weight_and_time_come_from_the_header() {
        let code = "; model printing time: 1h 2m 40s; total estimated time: 1h 9m 1s\n; total filament weight [g] : 1.25,2.5\n";
        assert_eq!(
            cost(code),
            Some(Cost {
                grams: 3.8,
                minutes: 63
            })
        );
        assert_eq!(cost("; model printing time: 1h"), None);
    }

    #[test]
    fn a_mesh_is_closed_only_with_all_its_faces() {
        let p = [[0f32, 0., 0.], [1., 0., 0.], [0., 1., 0.], [-0.0, 0., 1.]];
        let file = |faces: &[[usize; 3]]| {
            let mut data = vec![0; 80];
            data.extend(u32::try_from(faces.len()).unwrap().to_le_bytes());
            for face in faces {
                data.extend([0; 12]);
                for number in face.iter().flat_map(|i| p[*i]) {
                    data.extend(number.to_le_bytes());
                }
                data.extend([0; 2]);
            }
            data
        };
        let all = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]];
        let mesh = Mesh::parse(&file(&all)).unwrap();
        assert_eq!((mesh.points.len(), mesh.is_closed()), (4, true));
        assert!(!Mesh::parse(&file(&all[..3])).unwrap().is_closed());
        assert!(Mesh::parse(&file(&all)[..200]).is_none());
    }
}
