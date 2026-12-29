//! The supplies of the main board: 12 V for the lamps, 5 V for the Pico, which feeds the display from its 3.3 V, 20 V
//! for the motors. Limits at the corners, from the data sheets (TPSM33615 SNVSCB1, TPS1H200A, TCA9534A). Run it after a
//! change of any value: it stops at the first limit that does not hold.

use std::ops::RangeInclusive;

use crate::{Done, Error};

const REFERENCE: Range = 0.99..=1.01;
/// Watts of the lamps, display and Pico, before their converters.
const DESK: f64 = (12.0 * 0.75 + 5.0 * 0.5) / 0.85;
/// Amperes of the chips and lamps of a lever board (estimated).
const BOARD: f64 = 0.04;
/// Watts of a motor at the most.
const MOTOR: f64 = 7.0;
/// F1 carries 2.22 A at 50 degrees.
const FUSE: f64 = 2.2;

type Range = RangeInclusive<f64>;

fn ok(what: &str, measured: Range, allowed: Range, unit: &str) -> Done {
    let (least, most) = measured.into_inner();
    let (low, high) = allowed.into_inner();
    // The limits as they stand in the data sheets, without the noise of the calculation.
    let short = |v: f64| (v * 1e4).round() / 1e4;
    println!(
        "{what}: {least:.2} to {most:.2} {unit}, allowed {} to {}",
        short(low),
        short(high)
    );
    if low <= least && most <= high {
        return Ok(());
    }
    Err(format!("{what} is out of its limits").into())
}

/// The product of the least and of the most.
fn times(a: &Range, b: &Range) -> Range {
    a.start() * b.start()..=a.end() * b.end()
}

/// Least and most of a divider whose two resistors are off by 1 %.
fn corners(top: f64, bottom: f64, f: impl Fn(f64, f64) -> f64) -> Range {
    let all = [(0.99, 0.99), (0.99, 1.01), (1.01, 0.99), (1.01, 1.01)];
    let all = all.map(|(a, b)| f(top * a, bottom * b));
    let least = all.into_iter().fold(f64::INFINITY, f64::min);
    least..=all.into_iter().fold(0.0, f64::max)
}

/// What the firmware lets a motor take: motorWatts in src-firmware/firmware/protocol.h, the same count as here.
fn watts(volt: f64, amps: f64, levers: f64) -> f64 {
    let left = (amps.min(FUSE) * volt - DESK) / levers - BOARD * volt;
    MOTOR.min(0.355 * volt).min(left)
}

struct Converter {
    name: &'static str,
    out: f64,
    top: f64,
    bottom: f64,
    hertz: f64,
    amps: f64,
    allowed: Range,
    /// Output capacitance that it needs at the least (table 7-1), µF.
    needed: f64,
    /// What it has.
    capacitance: f64,
    /// From figure 8-7, 24 V in.
    efficiency: f64,
}

/// TPSM33615, data sheet SNVSCB1. 2 x 22 µF of X7R 25 V keep about 10 µF each at 12 V and 18 µF each at 5 V.
const CONVERTERS: [Converter; 2] = [
    Converter {
        name: "12 V",
        out: 12.0,
        top: 100e3,
        bottom: 9.1e3,
        hertz: 2.2e6,
        amps: 0.75,
        allowed: 11.4..=12.6,
        needed: 5.0,
        capacitance: 20.0,
        efficiency: 0.92,
    },
    Converter {
        name: "5 V",
        out: 5.0,
        top: 30e3,
        bottom: 7.5e3,
        hertz: 1e6,
        amps: 0.8,
        allowed: 4.75..=5.25,
        needed: 25.0,
        capacitance: 36.0,
        efficiency: 0.88,
    },
];

fn converters() -> Done {
    for c in &CONVERTERS {
        let ok = |what: &str, v, allowed, unit| ok(&format!("{} {what}", c.name), v, allowed, unit);
        let ratio = corners(c.top, c.bottom, |t, b| 1.0 + t / b);
        let rail = times(&ratio, &REFERENCE);
        ok("rail", rail, c.allowed.clone(), "V")?;
        let both = c.top * c.bottom / (c.top + c.bottom) / 1e3;
        ok("divider in parallel", both..=both, 5.0..=10.0, "kOhm")?;
        // The shortest pulse it can make is 75 ns, the shortest pause 85 ns.
        let pulse = |volt: f64| c.out / volt / c.hertz * 1e9;
        let pause = 1e9 / c.hertz - 85.0;
        ok(
            "pulse at 17.5 to 22 V",
            pulse(22.0)..=pulse(17.5),
            75.0..=pause,
            "ns",
        )?;
        ok("current", 0.0..=c.amps, 0.0..=1.5, "A")?;
        let have = c.capacitance..=c.capacitance;
        ok("output capacitors", have, c.needed..=10.0 * c.needed, "uF")?;
        // 54.1 degrees per watt on the test board of the standard, the board of the maker has 22.
        let warm = 50.0 + c.out * c.amps * (1.0 / c.efficiency - 1.0) * 54.1;
        ok("chip in air of 50 degrees", 50.0..=warm, 0.0..=125.0, "C")?;
    }

    Ok(())
}

/// The voltages that the chips read, and the gate of Q2.
fn signals() -> Done {
    // 1.16 to 1.3 V at EN rising, 0.275 to 0.404 V less falling.
    let on = corners(130e3, 10e3, |t, b| 1.0 + t / b);
    // Above a 15 V contract + 5 %, below 20 V - 5 % - the loss of a cable with 1.5 A.
    ok("12 V starts", times(&on, &(1.16..=1.3)), 15.8..=18.6, "V")?;
    let stop = times(&on, &(1.16 - 0.404..=1.3 - 0.275));
    println!("it stops at {:.1} to {:.1} V", stop.start(), stop.end());

    let divided = |volt: Range, top: f64, bottom: f64| {
        times(&volt, &corners(top, bottom, |t, b| b / (t + b)))
    };
    let logic = 0.7 * 3.3;
    ok(
        "V20_OK, from VCC of U3 through R17 and R35",
        divided(3.1..=3.5, 10e3, 100e3),
        logic..=5.5,
        "V",
    )?;
    ok(
        "VBUS_SENSE at 19 to 21 V",
        divided(19.0..=21.0, 68e3, 10e3),
        0.0..=3.3,
        "V",
    )?;
    ok(
        "USB_OK with 4.4 to 5.5 V from a computer",
        divided(4.4..=5.5, 10e3, 22e3),
        logic..=5.5,
        "V",
    )?;
    let gate = 21.5 * 105.0 / (105.0 + 20.9);
    ok(
        "gate of Q2 at 21.5 V, R5 and R6 with 5 %",
        0.0..=gate,
        0.0..=20.0,
        "V",
    )?;

    Ok(())
}

/// The whole desk on one charger, from the track of the board to the fuses of the modules.
fn desk() -> Done {
    // 1 oz copper: a track of 0.5 mm, 35 µm thick, warms by 10 degrees at this current (IPC-2221, outer layer).
    let track = 0.048 * 10f64.powf(0.44) * (0.5 / 0.0254 * 35.0 / 25.4f64).powf(0.725);
    let track = (track * 100.0).round() / 100.0;
    ok(
        "current at 20 V with everything on",
        0.0..=DESK / 19.0,
        0.0..=track,
        "A",
    )?;
    ok("current of the lamps", 0.0..=0.75, 0.0..=track, "A")?;

    // The whole desk behind one charger, at every voltage at which the firmware lets it run (MIN_VBUS_MV to
    // MAX_VBUS_MV): the lamps, display and Pico behind their converters, and for each lever its motor and its board.
    for (levers, charger) in [(1.0, 1.5), (2.0, 1.5), (3.0, 2.25), (4.0, 3.0)] {
        let most = |f: &dyn Fn(f64) -> f64| {
            (170..=220)
                .map(|v| f(f64::from(v) / 10.0))
                .fold(0.0, f64::max)
        };
        let lever = |v: f64| watts(v, charger, levers) / v + BOARD;
        let all = most(&|v| DESK / v + levers * lever(v));
        let what = format!("desk with {levers} motor levers, 17 to 22 V");
        ok(&what, 0.0..=all, 0.0..=charger.min(FUSE), "A")?;
        // Two modules on one side: the fuse holds 1.1 A at 23 degrees, 0.83 A at 50 and 0.73 A at 60 (data book of
        // Littelfuse, 1812L110/33). The ribbon stands 1 A, and U6 lets about 0.5 A into a module.
        if levers > 1.0 {
            let two = most(&|v| 2.0 * lever(v));
            ok(
                "  two of them on one ribbon, fuse F2 or F3 at 50 degrees",
                0.0..=two,
                0.0..=0.83,
                "A",
            )?;
        }
        let [a, b, c] = [17.0, 19.0, 20.0].map(|v| watts(v, charger, levers));
        println!("  a motor gets {a:.1} W at 17 V, {b:.1} W at 19 V, {c:.1} W at 20 V");
    }

    Ok(())
}

fn brake() -> Done {
    // The brake resistors of a lever board, 3 x 33 Ohm 1 % in series, should their transistor stay on: 21 V is the most
    // a charger gives, at 22.5 V, 21.8 to 23.2 with the error of the chip, the chopper starts.
    let resistor = |volt: f64| 0.0..=(volt / (3.0 * 33.0 * 0.99)).powi(2) * 33.0;
    ok(
        "one brake resistor with its transistor stuck on, 21 V",
        resistor(21.0),
        0.0..=2.0,
        "W",
    )?;
    ok(
        "one brake resistor at 23.2 V, the highest start of the chopper",
        resistor(23.2),
        0.0..=2.0,
        "W",
    )
}

pub fn run() -> Result<(), Error> {
    converters()?;
    signals()?;
    desk()?;
    brake()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_supplies_keep_their_limits() {
        super::run().unwrap();
    }
}
