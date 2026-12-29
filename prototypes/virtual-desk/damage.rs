//! How many damaged frames get through: `protocol::parse` of the app against millions of them.
use dragon_bridge::serial::protocol::{parse, with_checksum};

/// The same damage in every run (xorshift).
pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n
    }
}

type Damage = fn(&mut Vec<u8>, &mut Random);

const KINDS: [(&str, Damage); 4] = [
    ("lost bytes", |data, random| {
        let from = random.below(data.len());
        let to = (from + 1 + random.below(90)).min(data.len());
        data.drain(from..to);
    }),
    ("changed digits", |data, random| {
        let from = random.below(data.len());
        let to = (from + 2 + random.below(6)).min(data.len());
        for byte in data[from..to].iter_mut().filter(|b| b.is_ascii_digit()) {
            *byte = b'0' + random.below(10) as u8;
        }
    }),
    ("random bytes", |data, random| {
        let from = random.below(data.len());
        let to = (from + 1 + random.below(8)).min(data.len());
        data[from..to].fill_with(|| random.below(256) as u8);
    }),
    ("two flipped bits", |data, random| {
        for _ in 0..2 {
            let at = random.below(data.len());
            data[at] ^= 1 << random.below(8);
        }
    }),
];

/// Wrong frames the app would take, of `count` damages of each kind.
pub fn accepted(count: usize) -> Vec<(&'static str, usize)> {
    std::thread::scope(|scope| {
        let all = KINDS.map(|(name, damage)| (name, scope.spawn(move || wrong(count, damage))));
        all.map(|(name, thread)| (name, thread.join().unwrap()))
            .into()
    })
}

fn wrong(count: usize, damage: Damage) -> usize {
    let mut random = Random(1);
    let mut wrong = 0;
    for _ in 0..count {
        let sent = [frame(&mut random), frame(&mut random)];
        let mut data = sent.concat().into_bytes();
        damage(&mut data, &mut random);
        let good = sent.map(|f| parse(f.trim()).expect("a good frame"));
        for state in String::from_utf8_lossy(&data).lines().filter_map(parse) {
            let same = good
                .iter()
                .any(|g| g.axes == state.axes && g.buttons == state.buttons);
            wrong += usize::from(!same);
        }
    }
    wrong
}

fn frame(random: &mut Random) -> String {
    let [a, b, c] = [(); 3].map(|()| random.below(16384));
    let buttons = 1u64 << random.below(64);
    with_checksum(&format!(
        "$A,{a},{b},{c},-1,-1,-1,-1,-1,4681|B,{buttons:016X}"
    ))
}
