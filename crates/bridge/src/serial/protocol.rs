use super::menu::ScreenAction;
use crate::models::{AXIS_MAX, ControllerState, MAX_AXES, now_ms};

/// Values in a frame of the button panel. The desk sends `MAX_AXES`.
const PANEL_AXES: usize = 3;

/// Parse a raw serial line from Pico into `ControllerState`.
/// Format: $A,v0,v1,v2|B,XXXXXXXXXXXXXXXX|C,XXXX
pub fn parse(line: &str) -> Option<ControllerState> {
    let (axes, buttons) = checked(line)?.strip_prefix("$A,")?.split_once("|B,")?;

    // The panel has fewer: the length tells the two apart.
    let axes = axes
        .split(',')
        .map(|v| v.parse().ok().filter(|v| (-1..=AXIS_MAX).contains(v)))
        .collect::<Option<Vec<i32>>>()?;
    if ![PANEL_AXES, MAX_AXES].contains(&axes.len()) {
        return None;
    }

    if buttons.len() != 16 {
        return None;
    }
    let buttons = u64::from_str_radix(buttons, 16).ok()?;

    Some(ControllerState {
        axes,
        buttons,
        timestamp: now_ms(),
    })
}

/// What the driver did on the controller's screen, and in which row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenEvent {
    pub slot: usize,
    pub action: ScreenAction,
}

/// Parse what the driver did on the controller's screen: $E,<slot>,<action>[,<steps>]|C,XXXX
pub fn parse_screen_event(line: &str) -> Option<ScreenEvent> {
    let mut fields = checked(line)?.strip_prefix("$E,")?.split(',');
    let slot = fields.next()?.parse().ok()?;
    let action = match fields.next()? {
        "E" => ScreenAction::Edit,
        "T" => ScreenAction::Turn(fields.next()?.parse().ok()?),
        "P" => ScreenAction::Press,
        "B" => ScreenAction::Cancel,
        _ => return None,
    };
    Some(ScreenEvent { slot, action })
}

/// The Wi-Fi password of the desk, or its answer to one: $W,<text>|C,XXXX
pub fn parse_key(line: &str) -> Option<&str> {
    checked(line)?.strip_prefix("$W,")
}

/// A damaged line may hold a part of the password, so only its shape is shown.
pub fn for_the_log(line: &str) -> String {
    if checked(line).is_some() {
        return line.to_owned();
    }
    let hide = |c| if matches!(c, ',' | '|') { c } else { '?' };
    line.chars().map(hide).collect()
}

/// Finish a line for the Pico.
pub fn with_checksum(data: &str) -> String {
    format!("{data}|C,{:04X}\n", crc16(data))
}

/// The line without its checksum, if that is right.
fn checked(line: &str) -> Option<&str> {
    let (data, checksum) = line.split_once("|C,")?;
    (checksum == format!("{:04X}", crc16(data))).then_some(data)
}

/// CRC-16/IBM-3740: polynomial 0x1021, starts with 0xFFFF.
fn crc16(data: &str) -> u16 {
    data.bytes().fold(0xFFFF, |crc, byte| {
        (0..8).fold(crc ^ u16::from(byte) << 8, |crc, _| {
            crc << 1 ^ if crc & 0x8000 != 0 { 0x1021 } else { 0 }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_line() {
        // Build a valid line with correct checksum
        let data = "$A,8192,4096,0|B,00000000FFFF0000";
        let cs = crc16(data);
        let line = format!("{data}|C,{cs:04X}");
        let state = parse(&line).unwrap();
        assert_eq!(state.axes[0], 8192);
        assert_eq!(state.axes[1], 4096);
        assert_eq!(state.axes[2], 0);
        assert_eq!(state.buttons, 0xFFFF_0000);
    }

    /// The value every description of this CRC gives, and the same as in the firmware test.
    #[test]
    fn crc_of_the_check_string() {
        assert_eq!(crc16("123456789"), 0x29B1);
    }

    /// The frame the firmware test expects.
    #[test]
    fn parse_desk_frame() {
        let state = parse("$A,8192,4096,-1|B,08000000FFFF0000|C,7F72").unwrap();
        assert_eq!(state.axes, [8192, 4096, -1]);
        assert_eq!(state.axis(3), None);
        assert!(state.is_button_pressed(59) && state.is_button_pressed(16));
        assert!(!state.is_button_pressed(58) && !state.is_button_pressed(200));
        let json = serde_json::to_value(&state).unwrap();
        assert_eq!(json["buttons"], "8000000ffff0000");
        let nine = parse(with_checksum("$A,1,2,3,4,5,6,7,8,9|B,0000000000000000").trim()).unwrap();
        assert_eq!(nine.axes, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn parse_bad_checksum() {
        let line = "$A,8192,4096,0|B,00000000FFFF0000|C,9999";
        assert!(parse(line).is_none());
    }

    /// Bytes lost between two frames, from any place to any other.
    #[test]
    fn a_cut_frame_moves_nothing() {
        let first = with_checksum("$A,8183,9830,-1,-1,-1,-1,-1,-1,4681|B,0000000000000040");
        let second = with_checksum("$A,8202,9830,-1,-1,-1,-1,-1,-1,4681|B,0000000000000000");
        let both = format!("{first}{second}");
        let good = [&first, &second].map(|l| parse(l.trim()).unwrap());
        let mut wrong = Vec::new();
        for from in 0..both.len() {
            for to in from + 1..=both.len() {
                let (before, after) = (both.get(..from).unwrap(), both.get(to..).unwrap());
                let rest = format!("{before}{after}");
                for state in rest.lines().filter_map(parse) {
                    let same =
                        |g: &ControllerState| (&g.axes, g.buttons) == (&state.axes, state.buttons);
                    if !good.iter().any(same) {
                        wrong.push(rest.clone());
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} accepted: {:?}",
            wrong.len(),
            &wrong[..wrong.len().min(9)]
        );
    }

    #[test]
    fn parse_real_pico_frame() {
        let line = "$A,8183,10425,12059|B,0000000000000000|C,FC4A";
        let state = parse(line).expect("should parse real Pico frame");
        assert_eq!(state.axes[0], 8183);
        assert_eq!(state.axes[1], 10425);
        assert_eq!(state.axes[2], 12059);
        assert_eq!(state.buttons, 0);
    }

    #[test]
    fn screen_events() {
        let parse = |data: &str| parse_screen_event(with_checksum(data).trim());
        let event = |slot, action| Some(ScreenEvent { slot, action });
        assert_eq!(parse("$E,3,P"), event(3, ScreenAction::Press));
        assert_eq!(parse("$E,12,T,-2"), event(12, ScreenAction::Turn(-2)));
        assert_eq!(parse("$E,3,T"), None);
        assert_eq!(parse("$E,x,P"), None);
        assert_eq!(parse("$A,1,2,3"), None);
        assert_eq!(parse_screen_event("$E,3,P|C,0"), None);
    }
}
