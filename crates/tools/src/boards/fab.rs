//! Checks a board and makes its production files. Works on a private copy, so KiCad may stay open, and replaces nothing
//! until every check has passed.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::kicad::{self, Board, Inner, Name, cli};
use super::{gerber, jlc, parts};
use crate::{Done, Error};

/// Pictures, stock reports and the parts catalogue: not in git.
pub fn work() -> PathBuf {
    kicad::pcb().join("build")
}

/// Does the same for every name at the same time and keeps the order.
pub fn parallel<N: Sync, T: Send>(
    names: &[N],
    one: impl Fn(&N) -> Result<T, Error> + Sync,
) -> Vec<Result<T, String>> {
    std::thread::scope(|s| {
        let one = &one;
        let all: Vec<_> = names
            .iter()
            .map(|n| s.spawn(move || one(n).map_err(|e| e.to_string())))
            .collect();
        let end = |t: std::thread::ScopedJoinHandle<_>| t.join().unwrap_or(Err("stopped".into()));
        all.into_iter().map(end).collect()
    })
}

/// A file as it is to be written.
pub struct NewFile {
    pub path: PathBuf,
    pub content: Vec<u8>,
}

/// What stood at a path before it was replaced.
struct Replaced {
    path: PathBuf,
    old: Option<Vec<u8>>,
}

/// Puts all files into their places, or none: when one cannot be replaced, the others get their old content back.
pub fn replace(files: &[NewFile]) -> Done {
    let new = |path: &Path| path.with_added_extension("new");
    let put = |done: &mut Vec<Replaced>| -> Done {
        for (i, NewFile { path, content }) in files.iter().enumerate() {
            if path.is_dir() || files.iter().take(i).any(|f| f.path == *path) {
                return Err(format!("{} is a folder or named twice", path.display()).into());
            }
            std::fs::create_dir_all(path.parent().ok_or("no folder")?)?;
            std::fs::write(new(path), content)?;
        }
        for NewFile { path, .. } in files {
            let old = path.exists().then(|| std::fs::read(path)).transpose();
            let old = old.map_err(|e| format!("{}: {e}", path.display()))?;
            std::fs::rename(new(path), path)?;
            done.push(Replaced {
                path: path.clone(),
                old,
            });
        }
        Ok(())
    };
    let mut done = vec![];
    let Err(fault) = put(&mut done) else {
        return Ok(());
    };
    let mut text = vec![format!("nothing replaced: {fault}")];
    for Replaced { path, old } in done {
        let back = match old {
            Some(old) => std::fs::write(&path, old),
            None => std::fs::remove_file(&path),
        };
        if let Err(e) = back {
            text.push(format!(
                "except {}, which could not be restored: {e}",
                path.display()
            ));
        }
    }
    for NewFile { path, .. } in files {
        // Most are gone already, and the fault that is reported is the first one.
        drop(std::fs::remove_file(new(path)));
    }
    Err(text.join("\n").into())
}

/// A missing report, a disconnected item or a warning is a fault as well.
fn faults(erc: &Value, drc: &Value) -> Vec<String> {
    let mut out = vec![];
    let mut look = |report: &Value, key: &str| match report[key].as_array() {
        None => out.push(format!("no result: {key}")),
        Some(list) => {
            for f in list {
                let (kind, text) = (&f["type"], &f["description"]);
                out.push(format!("{key}: {kind} {text} {}", f["items"]));
            }
        }
    };
    for key in ["violations", "unconnected_items", "schematic_parity"] {
        look(drc, key);
    }
    let sheets = erc["sheets"].as_array().map_or(&[][..], Vec::as_slice);
    for sheet in sheets {
        look(sheet, "violations");
    }
    if sheets.is_empty() {
        out.push("no result: sheets".into());
    }
    out
}

/// ERC, DRC and whether the board and its schematic agree. `save` keeps the zones that were filled for it.
pub fn check_project(name: Name, directory: &Path, save: bool) -> Done {
    let work = tempfile::tempdir()?;
    let file = |kind: &str| directory.join(format!("desk-{name}.kicad_{kind}"));
    let (erc, drc) = (work.path().join("erc.json"), work.path().join("drc.json"));
    cli(&[
        &"sch",
        &"erc",
        &"--format",
        &"json",
        &"-o",
        &erc,
        &file("sch"),
    ])?;
    let board = file("pcb");
    let mut args: Vec<&dyn AsRef<std::ffi::OsStr>> = vec![
        &"pcb",
        &"drc",
        &"--format",
        &"json",
        &"--refill-zones",
        &"--schematic-parity",
    ];
    if save {
        args.push(&"--save-board");
    }
    args.extend([&"-o" as &dyn AsRef<_>, &drc, &board]);
    cli(&args)?;
    let read =
        |path| -> Result<Value, Error> { Ok(serde_json::from_slice(&std::fs::read(path)?)?) };
    let faults = faults(&read(&erc)?, &read(&drc)?);
    if faults.is_empty() {
        return Ok(());
    }
    Err(format!("{name}:\n{}", faults.join("\n")).into())
}

/// The ending of a Gerber file, as KiCad writes it and as the maker wants it.
pub struct Ending {
    pub kicad: String,
    pub jlc: &'static str,
}

/// The names that JLCPCB wants, by the ending that KiCad gives. They stay the same over versions of KiCad.
pub fn endings(inner: &[Inner]) -> Vec<Ending> {
    let ending = |kicad: String, jlc| Ending { kicad, jlc };
    let mut out: Vec<_> = ["GTL", "GBL", "GTS", "GBS", "GTO", "GBO", "GTP", "GBP"]
        .map(|e| ending(e.to_lowercase(), e))
        .into();
    out.push(ending("gm1".into(), "GKO"));
    out.extend(
        inner
            .iter()
            .enumerate()
            .map(|(i, l)| ending(format!("g{}", i + 1), l.ending())),
    );
    out
}

fn pack(name: Name, inner: &[Inner], from: &Path) -> Result<Vec<u8>, Error> {
    let stem = format!("desk-{name}");
    let mut files = vec![];
    for Ending {
        kicad: suffix,
        jlc: ending,
    } in endings(inner)
    {
        let mut found = vec![];
        for entry in std::fs::read_dir(from)? {
            let path = entry?.path();
            let ours = path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(&stem));
            if ours && path.extension().is_some_and(|e| *e == *suffix) {
                found.push(path);
            }
        }
        match &found[..] {
            [path] => files.push((format!("{stem}.{ending}"), path.clone())),
            _ => {
                return Err(
                    format!("{name}: {} files .{suffix}, one expected", found.len()).into(),
                );
            }
        }
    }
    for kind in ["PTH", "NPTH"] {
        let file = format!("{stem}-{kind}.drl");
        files.push((file.clone(), from.join(file)));
    }
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (file, path) in files {
        let content = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if content.is_empty() {
            return Err(format!("Empty fabrication file: {}", path.display()).into());
        }
        out.start_file(file, zip::write::SimpleFileOptions::default())?;
        out.write_all(&content)?;
    }
    Ok(out.finish()?.into_inner())
}

/// A board and the archive of its Gerber and drill files.
struct Fabricated {
    board: Board,
    archive: Vec<u8>,
}

/// The Gerber and drill files of a project, packed for the maker.
fn fabricate(name: Name, project: &Path, plots: &Path) -> Result<Fabricated, Error> {
    let pcb = project.join(format!("desk-{name}.kicad_pcb"));
    // A folder for KiCad ends with a slash.
    let folder = plots.join("");
    cli(&[&"pcb", &"export", &"gerbers", &"-o", &folder, &pcb])?;
    cli(&[
        &"pcb",
        &"export",
        &"drill",
        &"--excellon-separate-th",
        &"--excellon-oval-format",
        &"alternate",
        &"-o",
        &folder,
        &pcb,
    ])?;
    let board = Board::read_from(name, project)?;
    let archive = pack(name, &board.inner, plots)?;
    Ok(Fabricated { board, archive })
}

/// The files that differ between two archives. The lines with the time of the export do not count.
fn changed(old: &[u8], new: &[u8]) -> Result<Vec<String>, Error> {
    let read = |archive: &[u8]| -> Result<BTreeMap<String, Vec<String>>, Error> {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(archive))?;
        let mut files = BTreeMap::new();
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let text = std::io::read_to_string(&mut file)?;
            let dated = |l: &&str| l.contains("CreationDate") || l.contains(" date ");
            let lines = text.lines().filter(|l| !dated(l)).map(str::to_owned);
            files.insert(file.name()?.into_owned(), lines.collect());
        }
        Ok(files)
    };
    let (old, new) = (read(old)?, read(new)?);
    let names: std::collections::BTreeSet<_> = old.keys().chain(new.keys()).collect();
    let differs = names.into_iter().filter(|n| old.get(*n) != new.get(*n));
    Ok(differs.cloned().collect())
}

/// A picture of one side of the board.
fn render(pcb: &Path, side: &str, stage: &Path) -> Result<Vec<u8>, Error> {
    let out = stage.join(format!("{side}.png"));
    cli(&[
        &"pcb",
        &"render",
        &"--side",
        &side,
        &"--width",
        &"1400",
        &"--height",
        &"1100",
        &"--use-board-stackup-colors",
        &"-o",
        &out,
        &pcb,
    ])?;
    Ok(std::fs::read(out)?)
}

/// Checks the files as the maker gets them.
pub fn check(name: Name) -> Done {
    // On a copy, with its zones filled as `save` fills them.
    let stage = tempfile::tempdir()?;
    let (project, plots) = (stage.path().join("kicad"), stage.path().join("plots"));
    copy_folder(&kicad::projects(), &project)?;
    std::fs::create_dir(&plots)?;
    check_project(name, &project, true)?;
    let archive = std::fs::read(kicad::pcb().join(format!("gerber/desk-{name}.zip")))?;
    let fresh = fabricate(name, &project, &plots)?.archive;
    let old = changed(&archive, &fresh)?;
    if !old.is_empty() {
        let files = old.join(", ");
        return Err(format!("{name}: the board has changed since these were made: {files}. Run cargo tool board save {name}").into());
    }
    println!("{}", gerber::check(&Board::read(name)?, archive)?);
    Ok(())
}

pub fn save(name: Name) -> Done {
    let lock = kicad::projects().join(format!("~desk-{name}.kicad_pcb.lck"));
    if lock.exists() {
        println!("KiCad has {name} open: only what is saved there counts");
    }
    std::fs::create_dir_all(work())?;
    let stage = tempfile::Builder::new()
        .prefix("save.")
        .tempdir_in(work())?;
    let (project, plots) = (stage.path().join("kicad"), stage.path().join("plots"));
    copy_folder(&kicad::projects(), &project)?;
    std::fs::create_dir(&plots)?;
    check_project(name, &project, true)?;

    let sheet = project.join(format!("desk-{name}.kicad_sch"));
    let pcb = project.join(format!("desk-{name}.kicad_pcb"));
    let Fabricated { board, archive } = fabricate(name, &project, &plots)?;

    let picture = |side: &str| render(&pcb, side, stage.path());
    let drawing = || -> Result<Vec<u8>, Error> {
        let out = stage.path().join("sheet.pdf");
        cli(&[&"sch", &"export", &"pdf", &"-o", &out, &sheet])?;
        Ok(std::fs::read(out)?)
    };
    let mut made = BTreeMap::new();
    let jobs = ["gerber", "sheet", "top", "bottom"];
    let results = parallel(&jobs, |job| match *job {
        "gerber" => Ok(gerber::check(&board, archive.clone())?.into_bytes()),
        "sheet" => drawing(),
        side => picture(side),
    });
    for (job, result) in jobs.iter().zip(results) {
        made.insert(*job, result?);
    }
    let said = made
        .remove("gerber")
        .ok_or("no report on the Gerber files")?;
    println!("{}", String::from_utf8_lossy(&said));
    let jlc::Made {
        files: orders,
        said,
    } = jlc::files(name, &project)?;
    println!("{}", said.join("\n"));
    let list = jlc::PartsList {
        name,
        csv: orders.first().ok_or("no parts list")?.content.clone(),
    };
    // Only a report, and it needs the catalogue.
    if let Err(e) = parts::fees(&[list]) {
        println!("Feeder fees not known: {e}");
    }

    // Every check has passed.
    let to = |folder: &str, file: String| kicad::pcb().join(folder).join(file);
    let new = |path, content| NewFile { path, content };
    let mut files = vec![new(to("gerber", format!("desk-{name}.zip")), archive)];
    for (job, path) in [
        ("sheet", to("schematics", format!("desk-{name}.pdf"))),
        ("top", work().join(format!("{name}-top.png"))),
        ("bottom", work().join(format!("{name}-bottom.png"))),
    ] {
        files.push(new(path, made.remove(job).ok_or("a file is missing")?));
    }
    files.extend(orders);
    replace(&files)?;
    println!("saved {name}");

    // The same board in 3D. It can fail on its own, for example while SolidCraft is closed.
    // The production files are still good then.
    if let Err(e) = crate::cad::update_board(name) {
        println!(
            "3D model of {name} not updated: {e}\nLater: cargo tool cad boards {name}, then cargo tool cad links"
        );
    }
    Ok(())
}

fn copy_folder(from: &Path, to: &Path) -> Done {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn both_rule_checks_must_finish() {
        let erc = json!({"sheets": [{"violations": []}]});
        let drc = json!({"violations": [], "unconnected_items": [], "schematic_parity": []});
        assert_eq!(faults(&erc, &drc), [] as [std::string::String; 0]);
        for bad in [
            json!({}),
            json!({"sheets": []}),
            json!({"sheets": [{}]}),
            json!({"sheets": [{"violations": ["fault"]}]}),
        ] {
            assert!(!faults(&bad, &drc).is_empty(), "{bad}");
        }
        for key in ["violations", "unconnected_items", "schematic_parity"] {
            let mut bad = drc.clone();
            bad[key] = json!(["fault"]);
            assert!(!faults(&erc, &bad).is_empty(), "{key}");
            bad.as_object_mut().unwrap().remove(key);
            assert!(!faults(&erc, &bad).is_empty(), "no {key}");
        }
    }

    #[test]
    fn files_are_replaced_together_or_not_at_all() {
        let folder = tempfile::tempdir().unwrap();
        let path = |name: &str| folder.path().join(name);
        let read = |name: &str| std::fs::read_to_string(path(name)).ok();
        let all = |names: &[&str]| -> Vec<_> {
            names
                .iter()
                .map(|n| NewFile {
                    path: path(n),
                    content: b"new".to_vec(),
                })
                .collect()
        };
        std::fs::write(path("a"), "old").unwrap();
        std::fs::create_dir(path("folder")).unwrap();
        for wrong in [["a", "a"], ["a", "folder"]] {
            assert!(replace(&all(&wrong)).is_err());
            assert_eq!(read("a").as_deref(), Some("old"));
        }
        // The last one fails after the others were replaced: its old content cannot be read.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |m| std::fs::set_permissions(path("b"), std::fs::Permissions::from_mode(m));
            std::fs::write(path("b"), "old").unwrap();
            mode(0o000).unwrap();
            // Root reads it all the same.
            if read("b").is_none() {
                assert!(replace(&all(&["c", "a", "b"])).is_err());
                assert_eq!((read("a").as_deref(), read("c")), (Some("old"), None));
            }
            mode(0o644).unwrap();
        }
        replace(&all(&["a", "b", "c"])).unwrap();
        assert_eq!(read("c").as_deref(), Some("new"));
        // a, b, c and the folder: no leftovers.
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 4);
    }

    #[test]
    fn the_archive_keeps_the_inner_layers_and_both_drill_files() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str| folder.path().join(name);
        for ext in [
            "gtl", "gbl", "gts", "gbs", "gto", "gbo", "gtp", "gbp", "gm1", "g1", "g2",
        ] {
            std::fs::write(file(&format!("desk-lever-layer.{ext}")), ext).unwrap();
        }
        for kind in ["PTH", "NPTH"] {
            std::fs::write(file(&format!("desk-lever-{kind}.drl")), kind).unwrap();
        }
        let inner = [Inner::First, Inner::Second];
        let archive = pack(Name::Lever, &inner, folder.path()).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(archive)).unwrap();
        assert_eq!(archive.len(), 13);
        for (name, content) in [("G2L", "g1"), ("G3L", "g2"), ("GKO", "gm1")] {
            let mut entry = archive.by_name(&format!("desk-lever.{name}")).unwrap();
            assert_eq!(std::io::read_to_string(&mut entry).unwrap(), content);
        }
        std::fs::remove_file(file("desk-lever-layer.g1")).unwrap();
        assert!(pack(Name::Lever, &inner, folder.path()).is_err());
    }
}
