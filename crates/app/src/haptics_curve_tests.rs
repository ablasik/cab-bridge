//! The tests of the document and of the guards of the editor.

use serde_json::json;

use super::*;

fn base() -> Profile {
    from_preset(feel(1), "Training")
}

fn band() -> Guard {
    protected_range(feel(1), None)
}

#[test]
fn unmodified_curves_and_all_protected_knots_survive_quantization() {
    for preset in factory() {
        let p = from_preset(preset, &preset.en);
        let guard = protected_range(preset, None);
        assert_eq!(compile(&p, &guard).error, None, "{}", p.name);
        assert!(!extra_rest(&p.points, preset, &guard));
        assert_eq!(
            imported(&serde_json::to_string(&p).unwrap()),
            Some(p.clone())
        );
        for point in guard.brake.iter().chain([&guard.lo, &guard.hi]) {
            let mut changed = p.clone();
            let i = changed.points.iter().position(|a| a.x == point.x).unwrap();
            changed.points[i].away += 2;
            changed.points[i].back += 2;
            assert!(compile(&changed, &guard).error.is_some(), "{}", p.name);
        }
    }
}

#[test]
fn new_detent_restores_to_the_selected_angle_without_shifting_neutral_or_emergency_braking() {
    let band = band();
    let p = Profile {
        friction: 30,
        spring: 1,
        detents: vec![Detent {
            x: 1600,
            width: 800,
            force: 100,
        }],
        ..base()
    };
    let Compiled { points, error } = compile(&p, &band);
    assert_eq!(error, None);
    assert!(extra_rest(&points, feel(1), &band));
    assert!(sample_force(&points, 1400.0, 0.0) > 0.0);
    assert!(sample_force(&points, 1800.0, 0.0) < 0.0);
    assert_eq!(sample_force(&points, 0.0, 0.0), 0.0);
    assert_eq!(&points[..band.brake.len()], &band.brake[..]);
    for pt in &points {
        let x = f64::from(pt.x);
        assert!(sample_force(&points, x, 2.4) <= sample_force(&points, x, -2.4));
    }
    let mut motion = Motion {
        x: 14.0,
        velocity: 0.0,
    };
    for _ in 0..100 {
        motion = release(&points, &p, motion, 0.016);
    }
    let Motion { x, velocity } = motion;
    assert!(x > 15.0 && x < 16.0, "{x}");
    assert!(velocity.abs() < 0.0001);
}

#[test]
fn invalid_input_energy_injection_bad_slopes_brake_and_neutral_edits_cannot_arm() {
    let band = band();
    assert_eq!(imported("null"), None);
    let with = |key: &str, value: Value| {
        let mut json = serde_json::to_value(base()).unwrap();
        json[key] = value;
        imported(&json.to_string())
    };
    assert_eq!(with("points", json!([])), None);
    let mut reversed = base().points;
    reversed.reverse();
    for (key, value) in [
        ("version", json!(2)),
        ("gain", json!(200)),
        ("strength", json!(101)),
        ("strength", json!(24)),
        ("friction", json!(121)),
        ("spring", json!(11)),
        ("damping", json!(101)),
        ("name", json!("  ")),
        ("name", json!("x".repeat(65))),
        ("detents", json!([{ "x": 4444, "width": 100, "force": 1 }])),
        ("detents", json!([{ "x": 0, "width": 800, "force": 401 }])),
        (
            "detents",
            json!(vec![json!({ "x": 0, "width": 800, "force": 1 }); 9]),
        ),
        ("points", json!(reversed)),
    ] {
        assert_eq!(with(key, value.clone()), None, "{key} {value}");
    }
    assert_eq!(imported(&" ".repeat(32769)), None);
    let mut edit = base().points;
    edit.push(edit[0]);
    assert!(validate(&edit, &band).is_some());
    let detent = |x, force| Profile {
        detents: vec![Detent {
            x,
            width: 800,
            force,
        }],
        ..base()
    };
    assert!(compile(&detent(0, 150), &band).error.is_some());
    assert!(compile(&detent(-3700, 20), &band).error.is_some());
    let at = base().points.iter().position(|p| p.x == 4180).unwrap();
    for (away, back) in [(5, 0), (-180, 180), (602, 602), (599, 599)] {
        let mut p = base();
        (p.points[at].away, p.points[at].back) = (away, back);
        assert!(compile(&p, &band).error.is_some(), "{away} {back}");
    }
}

#[test]
fn every_limit_of_the_table_has_its_reason() {
    let guard = Guard {
        lo: Knot {
            x: -100,
            away: 0,
            back: 0,
        },
        hi: Knot {
            x: 100,
            away: 0,
            back: 0,
        },
        brake: Vec::new(),
    };
    let table = |at: i32, away: i32, back: i32| {
        let k = |x, away, back| Knot { x, away, back };
        let points = [
            k(-END, 0, 0),
            k(-100, 0, 0),
            k(100, 0, 0),
            k(at, away, back),
            k(END, 0, 0),
        ];
        validate(&points, &guard)
    };
    // 3.8 N per degree up, 2.4 N per degree down, both in hundredths.
    assert_eq!(table(200, 380, 380), None);
    assert_eq!(table(200, 381, 381), Some("Slope too steep"));
    assert_eq!(table(200, -240, -240), None);
    assert_eq!(table(200, -241, -241), Some("Slope too steep"));
    assert_eq!(table(1000, 0, 300), None);
    assert_eq!(table(1000, 0, 301), Some("Check directional resistance"));
    assert_eq!(table(1000, 1, 0), Some("Check directional resistance"));
    assert_eq!(table(2000, 600, 600), None);
    assert_eq!(table(2000, 601, 601), Some("Force exceeds 6 N"));
    let many: Vec<Knot> = (0..81)
        .map(|x| Knot {
            x,
            away: 0,
            back: 0,
        })
        .collect();
    assert_eq!(validate(&many, &guard), Some("Too many points"));
}

#[test]
fn a_point_moves_only_as_far_as_the_limits_let_it() {
    let (p, band) = (base(), band());
    let moved = |i, ways, x, force| move_point(&p, i, ways, &band, Spot { x, force });
    let away = Ways::One(Way::Away);
    let locked = p.points.iter().position(|k| band.locked(k.x)).unwrap();
    assert_eq!(
        moved(locked, Ways::Both, 0, 0),
        None,
        "the emergency segment does not move"
    );
    let at = p.points.iter().position(|k| k.x == 4180).unwrap();
    assert_eq!(moved(at, Ways::Both, 0, 0), None);
    let far = moved(at, Ways::Both, 9999, 9999).unwrap();
    assert_eq!(far.points[at].x, p.points[at + 1].x - 1);
    assert!(far.points[at].back <= 600);
    assert_eq!(validate(&far.points, &band), None);
    // One direction alone stays at most 3 N from the other one, and never above it.
    let low = moved(at, away, 4180, -600).unwrap();
    assert!(low.points[at].back - low.points[at].away <= 300);
    let high = moved(at, away, 4180, 600).unwrap();
    assert!(high.points[at].away <= high.points[at].back);
}

#[test]
fn the_neutral_point_of_the_desk_moves_the_protected_segment() {
    let lever: Lever = serde_json::from_value(json!({
        "source": 6, "points": 7, "low": 0, "neutral": 12288, "high": 16383,
        "emergency": 30.0, "brake": 0, "feel": 1
    }))
    .unwrap();
    let guard = protected_range(feel(1), Some(&lever));
    // (12288 - 8191) * 36000 / 16000 = 9218, beyond the travel: the last segment.
    assert_eq!(guard.hi.x, END);
    assert!(guard.brake.last().unwrap().x >= -END + 300 * 9 + 200);
}

#[test]
fn a_renamed_vehicle_gets_no_curve_of_an_earlier_one() {
    let key = |name| binding(name, Side::Brake);
    let mut links = BTreeMap::from([
        (key("Old"), "Soft".to_owned()),
        (binding("New", Side::Drive), "Stale".to_owned()),
    ]);
    rename(&mut links, "Old", "New", false);
    assert_eq!(links, BTreeMap::from([(key("New"), "Soft".to_owned())]));
}

#[test]
fn vehicle_links_are_independent_per_side_and_removed_with_the_document() {
    let (mut saved, mut links) = (vec![json!({ "from": "a later version" })], BTreeMap::new());
    assert_eq!(
        binding("Impuls", Side::Brake),
        r#"["Impuls",1]"#,
        "as it is saved"
    );
    links.insert(binding("Impuls", Side::Drive), "Training".to_owned());
    assert!(upsert(&mut saved, &base()));
    assert_eq!(links.get(&binding("Impuls", Side::Brake)), None);
    assert_eq!(links.get(&binding("Traxx", Side::Drive)), None);
    assert!(upsert(
        &mut saved,
        &Profile {
            damping: 80,
            ..base()
        }
    ));
    let curves = library(&saved);
    assert_eq!((curves.len(), curves[0].damping), (1, 80));
    remove(&mut saved, &mut links, "Training");
    assert_eq!(saved, [json!({ "from": "a later version" })]);
    assert!(links.is_empty());
    let mut full: Vec<Value> = (0..160).map(|n| json!({ "name": n.to_string() })).collect();
    assert!(!upsert(&mut full, &base()));
}
