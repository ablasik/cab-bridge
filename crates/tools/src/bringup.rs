//! The settings page of the desk without a board: the whole firmware with a simulated desk, <http://localhost:8123>.

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::Duration;

use dragon_bridge_firmware::http::{Ends, Received, Request};
use dragon_bridge_firmware::module::{ModuleId, Place, Side};
use dragon_bridge_firmware::network::CABLE_ADDRESS;
use dragon_bridge_simulator::bench::World;
use dragon_bridge_simulator::whole::Whole;

use crate::{Done, Error};

const DRIVE: ModuleId = ModuleId::LEFT_FIRST;
const BRAKE: ModuleId = ModuleId::new(Side::Right, Place::First);

/// `fresh` was just switched on, `good` is ready to drive, `faults` has several broken parts, `panel` is the button panel
/// without a desk.
fn desk(scene: &str) -> Result<Whole, Error> {
    let mut desk = Whole::new(World::new(scene != "panel"));
    desk.go(8000);
    match scene {
        "fresh" | "panel" => return Ok(desk),
        "good" | "faults" => {}
        other => return Err(format!("{other}: fresh, good, faults or panel").into()),
    }
    for (lever, id) in [(0, DRIVE), (1, BRAKE)] {
        for (point, degrees) in [("low", -44.3), ("high", 44.3)] {
            desk.world().hand(id).degrees = degrees;
            desk.go(500);
            let form = format!("lever={lever}&point={point}");
            desk.ask("POST", "/api/calibrate", &form);
        }
    }
    desk.world().hand(DRIVE).degrees = 0.0;
    desk.go(1000);
    if scene == "faults" {
        let mut world = desk.world();
        // The wire of its temperature sensor is broken.
        world.ribbons.chip(DRIVE).temperature = 20;
        world.ribbons.plug(BRAKE, false);
        world.chips.damage.lamps_shorted = true;
        world.press(0, true);
        drop(world);
        desk.go(5000);
    }
    Ok(desk)
}

/// The whole request. Nothing for a connection that a browser only opened for later.
fn read(stream: &mut TcpStream) -> std::io::Result<Option<Request>> {
    stream.set_read_timeout(Some(Duration::from_millis(200)))?;
    let mut all = Vec::new();
    let mut some = [0; 4096];
    loop {
        match stream.read(&mut some) {
            Ok(0) => return Ok(None),
            Ok(got) => all.extend_from_slice(some.get(..got).unwrap_or_default()),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Ok(None);
            }
            Err(e) => return Err(e),
        }
        // The desk only knows its own names.
        let text = String::from_utf8_lossy(&all);
        let text = text.replacen("Host: localhost:8123", "Host: 192.168.7.1", 1);
        match Request::read(text.as_bytes()) {
            Received::Part => {}
            Received::Whole(request) => return Ok(Some(request)),
            Received::Bad => return Ok(None),
        }
    }
}

fn answer(desk: &mut Whole, stream: &mut TcpStream) -> std::io::Result<()> {
    let Some(request) = read(stream)? else {
        return Ok(());
    };
    let ends = Ends {
        local: CABLE_ADDRESS,
        remote: Ipv4Addr::new(192, 168, 7, 2),
    };
    let answer = desk.station.answer(&request, ends);
    stream.write_all(answer.head().as_bytes())?;
    for part in answer.body() {
        stream.write_all(part.as_bytes())?;
    }
    Ok(())
}

pub fn run(scene: &str) -> Done {
    const STEP: u64 = 20;
    let mut desk = desk(scene)?;
    let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 8123))?;
    server.set_nonblocking(true)?;
    println!("http://localhost:8123");
    loop {
        desk.go(STEP);
        while let Ok((mut stream, _)) = server.accept() {
            stream.set_nonblocking(false)?;
            // A browser that went away is no reason to stop.
            if let Err(e) = answer(&mut desk, &mut stream) {
                println!("{e}");
            }
        }
        std::thread::sleep(Duration::from_millis(STEP));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dragon_bridge_simulator::whole::body;

    #[test]
    fn every_scene_has_a_page() {
        for scene in ["fresh", "good", "faults", "panel"] {
            let mut desk = desk(scene).unwrap();
            let page = body(&desk.ask("GET", "/", ""));
            assert!(page.contains("</form>"), "{scene}");
            // The first question starts the search for the boards.
            desk.ask("GET", "/diagnosis", "");
            desk.go(1000);
            let found = body(&desk.ask("GET", "/diagnosis", ""));
            let bad = found.contains("check-row bad");
            assert_eq!(bad, scene == "faults", "{scene}: {found}");
        }
        assert!(desk("other").is_err());
    }
}
