//! What the co-op link sends: one UDP datagram per message, little-endian, behind a magic and a version
//! (`docs/werfesr-coop.md`). A datagram that is not ours, of another version, or cut short is dropped.

/// Every datagram starts with this.
pub const MAGIC: [u8; 4] = *b"WFCP";
/// Changed whenever a message's layout changes: two builds of different versions do not talk.
pub const VERSION: u8 = 1;
/// The largest datagram either side sends or reads.
pub const MAX_DATAGRAM: usize = 512;

const HEADER: usize = 4 + 1 + 1 + 4 + 4;

/// A player's state as one game sends it to the other.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerState {
    /// Where the player stands, metres.
    pub position: [f32; 3],
    /// Which way they face, degrees.
    pub heading: f32,
    /// How fast they move, metres a second (to move their stand-in smoothly between messages).
    pub velocity: [f32; 3],
    /// The player's model (a model key of the title).
    pub model: u64,
    /// The vehicle they are in: its model key and its place, when in one.
    pub vehicle: Option<VehicleState>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleState {
    pub model: u64,
    pub position: [f32; 3],
    /// Pitch, roll, heading in degrees.
    pub rotation: [f32; 3],
    pub velocity: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// "I am here": sent by the guest until the host answers, and by both now and then to keep the link.
    Hello,
    /// The sender's player.
    State(PlayerState),
    /// The sender stops (co-op off, game closing).
    Bye,
    /// The host's time of day, for the guest to take.
    Clock { hour: u8, minute: u8 },
}

impl Message {
    fn kind(&self) -> u8 {
        match self {
            Message::Hello => 1,
            Message::State(_) => 2,
            Message::Bye => 3,
            Message::Clock { .. } => 4,
        }
    }
}

/// A datagram: the message, its sequence number (later ones win) and the sender's clock in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Datagram {
    pub seq: u32,
    pub time_ms: u32,
    pub message: Message,
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f3(&mut self, v: [f32; 3]) {
        v.into_iter().for_each(|x| self.f32(x));
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn u64(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }
    /// A float, refused when it is not a finite number of sensible size (a world is a few km wide).
    fn f32(&mut self) -> Option<f32> {
        self.take().map(f32::from_le_bytes).filter(|v| v.is_finite() && v.abs() < 1.0e6)
    }
    fn f3(&mut self) -> Option<[f32; 3]> {
        Some([self.f32()?, self.f32()?, self.f32()?])
    }
}

impl Datagram {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer(Vec::with_capacity(96));
        w.0.extend_from_slice(&MAGIC);
        w.u8(VERSION);
        w.u8(self.message.kind());
        w.u32(self.seq);
        w.u32(self.time_ms);
        if let Message::Clock { hour, minute } = &self.message {
            w.u8(*hour);
            w.u8(*minute);
        }
        if let Message::State(s) = &self.message {
            w.f3(s.position);
            w.f32(s.heading);
            w.f3(s.velocity);
            w.u64(s.model);
            match &s.vehicle {
                None => w.u8(0),
                Some(v) => {
                    w.u8(1);
                    w.u64(v.model);
                    w.f3(v.position);
                    w.f3(v.rotation);
                    w.f3(v.velocity);
                }
            }
        }
        debug_assert!(w.0.len() <= MAX_DATAGRAM);
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Option<Datagram> {
        if bytes.len() < HEADER || bytes.len() > MAX_DATAGRAM || bytes[..4] != MAGIC || bytes[4] != VERSION {
            return None;
        }
        let kind = bytes[5];
        let mut r = Reader(&bytes[6..]);
        let seq = r.u32()?;
        let time_ms = r.u32()?;
        let message = match kind {
            1 => Message::Hello,
            3 => Message::Bye,
            4 => {
                let (hour, minute) = (r.u8()?, r.u8()?);
                if hour > 23 || minute > 59 {
                    return None;
                }
                Message::Clock { hour, minute }
            }
            2 => {
                let position = r.f3()?;
                let heading = r.f32()?;
                let velocity = r.f3()?;
                let model = r.u64()?;
                let vehicle = match r.u8()? {
                    0 => None,
                    1 => Some(VehicleState { model: r.u64()?, position: r.f3()?, rotation: r.f3()?, velocity: r.f3()? }),
                    _ => return None,
                };
                Message::State(PlayerState { position, heading, velocity, model, vehicle })
            }
            _ => return None,
        };
        // Nothing may follow the message.
        r.0.is_empty().then_some(Datagram { seq, time_ms, message })
    }
}

/// Whether sequence number `a` is newer than `b` (numbers wrap round).
pub fn newer(a: u32, b: u32) -> bool {
    a != b && a.wrapping_sub(b) < u32::MAX / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> PlayerState {
        PlayerState {
            position: [-1234.5, 2345.25, 31.0],
            heading: 271.5,
            velocity: [3.0, -1.5, 0.0],
            model: 0x1234_5678_9ABC_DEF0,
            vehicle: Some(VehicleState {
                model: 0x0FED_CBA9_8765_4321,
                position: [-1230.0, 2340.0, 30.5],
                rotation: [1.0, -2.0, 270.0],
                velocity: [12.0, 0.5, 0.0],
            }),
        }
    }

    #[test]
    fn every_message_comes_back_as_it_went() {
        for message in [Message::Hello, Message::Bye, Message::Clock { hour: 23, minute: 59 }, Message::State(state()), Message::State(PlayerState { vehicle: None, ..state() })] {
            let d = Datagram { seq: 0xFFFF_FFFE, time_ms: 123_456, message };
            assert_eq!(Datagram::decode(&d.encode()), Some(d));
        }
    }

    #[test]
    fn foreign_damaged_or_other_version_datagrams_are_dropped() {
        let good = Datagram { seq: 1, time_ms: 2, message: Message::State(state()) }.encode();
        assert!(Datagram::decode(&good).is_some());
        assert_eq!(Datagram::decode(&good[..good.len() - 1]), None, "cut short");
        let mut longer = good.clone();
        longer.push(0);
        assert_eq!(Datagram::decode(&longer), None, "trailing bytes");
        let mut other = good.clone();
        other[4] = VERSION + 1;
        assert_eq!(Datagram::decode(&other), None, "another version");
        let mut foreign = good.clone();
        foreign[0] = b'X';
        assert_eq!(Datagram::decode(&foreign), None, "not ours");
        let mut nan = good.clone();
        nan[14..18].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(Datagram::decode(&nan), None, "not a number");
        assert_eq!(Datagram::decode(&[]), None);
        let mut clock = Datagram { seq: 1, time_ms: 2, message: Message::Clock { hour: 1, minute: 2 } }.encode();
        clock[14] = 24;
        assert_eq!(Datagram::decode(&clock), None, "no such hour");
    }

    #[test]
    fn sequence_numbers_wrap_round() {
        assert!(newer(2, 1));
        assert!(!newer(1, 2));
        assert!(newer(0, u32::MAX));
        assert!(!newer(5, 5));
    }
}
