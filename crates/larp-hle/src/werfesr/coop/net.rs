//! The co-op link: one UDP socket and a thread that reads it (`docs/werfesr-coop.md`).
//!
//! - **host**: listens on a port; the first peer that says Hello is the other player.
//! - **join**: sends Hello to the host until it answers, then the same as the host.
//! - **echo**: no network; what is sent comes back [`ECHO_DELAY`] later, a little to the side, so one PC
//!   sees itself as the "other player" and every stage can be tried alone.
//!
//! The game's thread only ever calls [`Link::send`] and [`Link::latest`], which never block.

use std::collections::VecDeque;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::wire::{Datagram, MAX_DATAGRAM, Message, PlayerState, newer};

pub const DEFAULT_PORT: u16 = 7777;
/// How late the echo mode hands a state back, and how far to the side.
pub const ECHO_DELAY: Duration = Duration::from_millis(1000);
pub const ECHO_SIDE: f32 = 3.0;
/// Without a datagram from the peer for this long, the other player is gone.
pub const PEER_TIMEOUT: Duration = Duration::from_secs(5);
/// How often Hello goes out while no peer answers, and as a keep-alive.
const HELLO_EVERY: Duration = Duration::from_millis(500);
/// How many of the other player's states are kept to show them between two (`interpolate`).
const HISTORY: usize = 32;
/// How far ahead of the newest state the other player is moved on along their speed, at most.
pub const EXTRAPOLATE_AT_MOST: Duration = Duration::from_millis(250);

/// What `LARP_COOP` asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Host { port: u16 },
    Join { host: String, port: u16 },
    Echo,
}

impl Mode {
    /// `host`, `host:PORT`, `join:ADDRESS`, `join:ADDRESS:PORT`, `echo`; anything else (or nothing): off.
    pub fn parse(text: &str) -> Option<Mode> {
        let t = text.trim();
        let lower = t.to_ascii_lowercase();
        if lower == "echo" {
            return Some(Mode::Echo);
        }
        if lower == "host" {
            return Some(Mode::Host { port: DEFAULT_PORT });
        }
        if let Some(port) = lower.strip_prefix("host:") {
            return port.parse().ok().filter(|&p| p != 0).map(|port| Mode::Host { port });
        }
        let rest = t.get(5..).filter(|_| lower.starts_with("join:"))?.trim();
        if rest.is_empty() {
            return None;
        }
        // ADDRESS:PORT when the part after the last colon is a port and the address is no bare IPv6 one.
        match rest.rsplit_once(':') {
            Some((host, port)) if !host.contains(':') && !host.is_empty() => {
                port.parse().ok().filter(|&p| p != 0).map(|port| Mode::Join { host: host.to_owned(), port })
            }
            _ => Some(Mode::Join { host: rest.to_owned(), port: DEFAULT_PORT }),
        }
    }
}

/// What the other player last sent, and when it arrived.
#[derive(Clone, Copy, Debug)]
pub struct Remote {
    pub state: PlayerState,
    pub at: Instant,
}

struct Shared {
    peer: Mutex<Option<SocketAddr>>,
    latest: Mutex<Option<(u32, Remote)>>,
    last_heard: Mutex<Option<Instant>>,
    /// The host's time of day, until taken.
    clock: Mutex<Option<(u8, u8)>>,
    /// The other player's last states: the sender's clock (ms), when each came, the state.
    history: Mutex<VecDeque<(u32, Instant, PlayerState)>>,
    /// Datagrams of the other player taken, for the log.
    received: AtomicU64,
    stop: AtomicBool,
}

pub struct Link {
    mode: Mode,
    socket: Option<UdpSocket>,
    shared: Arc<Shared>,
    seq: AtomicU32,
    started: Instant,
    echo: Mutex<VecDeque<(Instant, PlayerState)>>,
    last_hello: Mutex<Option<Instant>>,
    /// States sent, for the log.
    sent: AtomicU64,
}

impl Link {
    /// Opens the link for `mode` (the socket bound, its reading thread started).
    pub fn open(mode: Mode) -> std::io::Result<Link> {
        let shared = Arc::new(Shared {
            peer: Mutex::new(None),
            latest: Mutex::new(None),
            last_heard: Mutex::new(None),
            clock: Mutex::new(None),
            history: Mutex::new(VecDeque::new()),
            received: AtomicU64::new(0),
            stop: AtomicBool::new(false),
        });
        let socket = match &mode {
            Mode::Echo => None,
            Mode::Host { port } => Some(UdpSocket::bind(("0.0.0.0", *port))?),
            Mode::Join { host, port } => {
                let to = (host.as_str(), *port)
                    .to_socket_addrs()?
                    .find(SocketAddr::is_ipv4)
                    .ok_or_else(|| std::io::Error::other(format!("{host}: no IPv4 address")))?;
                *shared.peer.lock().unwrap_or_else(|e| e.into_inner()) = Some(to);
                Some(UdpSocket::bind(("0.0.0.0", 0))?)
            }
        };
        if let Some(socket) = &socket {
            socket.set_read_timeout(Some(Duration::from_millis(200)))?;
            let reader = socket.try_clone()?;
            let shared = Arc::clone(&shared);
            let host = matches!(mode, Mode::Host { .. });
            std::thread::Builder::new().name("werfesr coop".into()).spawn(move || read_loop(&reader, &shared, host))?;
        }
        Ok(Link {
            mode,
            socket,
            shared,
            seq: AtomicU32::new(0),
            started: Instant::now(),
            echo: Mutex::new(VecDeque::new()),
            last_hello: Mutex::new(None),
            sent: AtomicU64::new(0),
        })
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    /// The address the link talks to (none yet for a host no one has joined).
    pub fn peer(&self) -> Option<SocketAddr> {
        *self.shared.peer.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether the other player was heard within [`PEER_TIMEOUT`] (echo: always).
    pub fn connected(&self) -> bool {
        self.mode == Mode::Echo
            || self.shared.last_heard.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < PEER_TIMEOUT)
    }

    fn datagram(&self, message: Message) -> Vec<u8> {
        let seq = self.seq.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        Datagram { seq, time_ms: self.started.elapsed().as_millis() as u32, message }.encode()
    }

    fn send_raw(&self, message: Message) {
        let (Some(socket), Some(peer)) = (&self.socket, self.peer()) else { return };
        // A full buffer or an unreachable peer loses one message; the next one follows.
        let _ = socket.send_to(&self.datagram(message), peer);
    }

    /// Sends this player's state (and Hello now and then). Never blocks.
    pub fn send(&self, state: PlayerState) {
        self.sent.fetch_add(1, Ordering::Relaxed);
        if self.mode == Mode::Echo {
            let mut queue = self.echo.lock().unwrap_or_else(|e| e.into_inner());
            queue.push_back((Instant::now(), state));
            while queue.len() > 256 {
                queue.pop_front();
            }
            return;
        }
        let hello_due = {
            let mut last = self.last_hello.lock().unwrap_or_else(|e| e.into_inner());
            let due = last.is_none_or(|t| t.elapsed() >= HELLO_EVERY);
            if due {
                *last = Some(Instant::now());
            }
            due
        };
        if hello_due {
            self.send_raw(Message::Hello);
        }
        self.send_raw(Message::State(state));
    }

    /// What the other player last sent (echo: this player's own state of [`ECHO_DELAY`] ago, to the side).
    pub fn latest(&self) -> Option<Remote> {
        if self.mode == Mode::Echo {
            let mut queue = self.echo.lock().unwrap_or_else(|e| e.into_inner());
            let mut out = None;
            while queue.front().is_some_and(|(t, _)| t.elapsed() >= ECHO_DELAY) {
                out = queue.pop_front();
            }
            if let Some((t, s)) = out {
                // Put back the newest due one so it stays the latest until a newer is due.
                queue.push_front((t, s));
            }
            return out.map(|(t, mut s)| {
                s.position[0] += ECHO_SIDE;
                if let Some(v) = &mut s.vehicle {
                    v.position[0] += ECHO_SIDE;
                }
                Remote { state: s, at: t + ECHO_DELAY }
            });
        }
        if !self.connected() {
            return None;
        }
        self.shared.latest.lock().unwrap_or_else(|e| e.into_inner()).map(|(_, r)| r)
    }

    /// Sends the host's time of day (nothing in echo mode).
    pub fn send_clock(&self, hour: u8, minute: u8) {
        self.send_raw(Message::Clock { hour, minute });
    }

    /// The other side's time of day, once, when one came.
    pub fn take_clock(&self) -> Option<(u8, u8)> {
        self.shared.clock.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    /// The other player as they were [`delay`](Duration) ago, between the two states that bracket that moment
    /// (smooth whatever the datagrams' jitter), or moved on along their speed past the newest one
    /// (at most [`EXTRAPOLATE_AT_MOST`]). Echo: the delayed state as it is.
    pub fn sample(&self, delay: Duration) -> Option<PlayerState> {
        if self.mode == Mode::Echo {
            return self.latest().map(|r| r.state);
        }
        if !self.connected() {
            return None;
        }
        let history = self.shared.history.lock().unwrap_or_else(|e| e.into_inner());
        let list: Vec<(u32, Instant, PlayerState)> = history.iter().copied().collect();
        interpolate(&list, Instant::now(), delay)
    }

    /// (states sent, datagrams of the other player taken), for the log.
    pub fn counts(&self) -> (u64, u64) {
        (self.sent.load(Ordering::Relaxed), self.shared.received.load(Ordering::Relaxed))
    }

    /// Says Bye and stops the reading thread.
    pub fn close(&self) {
        self.send_raw(Message::Bye);
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

fn read_loop(socket: &UdpSocket, shared: &Shared, host: bool) {
    let mut buf = [0u8; MAX_DATAGRAM + 1];
    while !shared.stop.load(Ordering::Relaxed) {
        let Ok((n, from)) = socket.recv_from(&mut buf) else { continue };
        let Some(d) = Datagram::decode(&buf[..n]) else { continue };
        {
            let mut peer = shared.peer.lock().unwrap_or_else(|e| e.into_inner());
            let quiet = shared.last_heard.lock().unwrap_or_else(|e| e.into_inner()).is_none_or(|t| t.elapsed() >= PEER_TIMEOUT);
            match *peer {
                // The host takes the first player who says Hello; others are not answered.
                None if host && d.message == Message::Hello => *peer = Some(from),
                // Heard again after a silence: its game may have been started anew, with its numbers from 1.
                Some(p) if p == from && quiet => {
                    *shared.latest.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    shared.history.lock().unwrap_or_else(|e| e.into_inner()).clear();
                }
                Some(p) if p == from => {}
                // The guest gone quiet (its game closed without Bye): a player saying Hello is the new one.
                Some(_) if host && quiet && d.message == Message::Hello => {
                    *peer = Some(from);
                    *shared.latest.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    shared.history.lock().unwrap_or_else(|e| e.into_inner()).clear();
                }
                _ => continue,
            }
        }
        *shared.last_heard.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        match d.message {
            Message::Hello => {
                if host {
                    // Answered so the guest knows the host is there.
                    let reply = Datagram { seq: 0, time_ms: 0, message: Message::Hello }.encode();
                    let _ = socket.send_to(&reply, from);
                }
            }
            Message::State(state) => {
                shared.received.fetch_add(1, Ordering::Relaxed);
                let mut latest = shared.latest.lock().unwrap_or_else(|e| e.into_inner());
                if latest.is_none_or(|(seq, _)| newer(d.seq, seq)) {
                    let now = Instant::now();
                    *latest = Some((d.seq, Remote { state, at: now }));
                    let mut history = shared.history.lock().unwrap_or_else(|e| e.into_inner());
                    // A clock that went back (the other game restarted): what came before is another run.
                    if history.back().is_some_and(|(ms, _, _)| *ms > d.time_ms) {
                        history.clear();
                    }
                    history.push_back((d.time_ms, now, state));
                    while history.len() > HISTORY {
                        history.pop_front();
                    }
                }
            }
            Message::Clock { hour, minute } => {
                // Only the host's clock counts.
                if !host {
                    *shared.clock.lock().unwrap_or_else(|e| e.into_inner()) = Some((hour, minute));
                }
            }
            Message::Bye => {
                *shared.last_heard.lock().unwrap_or_else(|e| e.into_inner()) = None;
                *shared.latest.lock().unwrap_or_else(|e| e.into_inner()) = None;
                shared.history.lock().unwrap_or_else(|e| e.into_inner()).clear();
                if host {
                    *shared.peer.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
            }
        }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// An angle in degrees between `a` and `b` the short way round.
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let d = (b - a + 540.0).rem_euclid(360.0) - 180.0;
    (a + d * t).rem_euclid(360.0)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| lerp(a[i], b[i], t))
}

/// The other player at `delay` before now, from their states `list` (oldest first: the sender's clock in ms,
/// when each came, the state).
pub fn interpolate(list: &[(u32, Instant, PlayerState)], now: Instant, delay: Duration) -> Option<PlayerState> {
    let &(newest_ms, newest_at, newest) = list.last()?;
    // The moment shown, on the sender's clock.
    let target = f64::from(newest_ms) + now.saturating_duration_since(newest_at).as_secs_f64() * 1000.0 - delay.as_secs_f64() * 1000.0;
    if target >= f64::from(newest_ms) {
        let ahead = ((target - f64::from(newest_ms)) / 1000.0).min(EXTRAPOLATE_AT_MOST.as_secs_f64()) as f32;
        let mut s = newest;
        s.position = std::array::from_fn(|i| s.position[i] + s.velocity[i] * ahead);
        if let Some(v) = &mut s.vehicle {
            v.position = std::array::from_fn(|i| v.position[i] + v.velocity[i] * ahead);
        }
        return Some(s);
    }
    let i = list.iter().position(|(ms, _, _)| f64::from(*ms) > target)?;
    if i == 0 {
        return Some(list[0].2);
    }
    let (ams, _, a) = list[i - 1];
    let (bms, _, b) = list[i];
    let t = if bms > ams { ((target - f64::from(ams)) / f64::from(bms - ams)).clamp(0.0, 1.0) as f32 } else { 1.0 };
    let near = if t < 0.5 { a } else { b };
    let vehicle = match (a.vehicle, b.vehicle) {
        (Some(va), Some(vb)) if va.model == vb.model => Some(super::wire::VehicleState {
            model: vb.model,
            position: lerp3(va.position, vb.position, t),
            rotation: std::array::from_fn(|k| lerp_angle(va.rotation[k], vb.rotation[k], t)),
            velocity: lerp3(va.velocity, vb.velocity, t),
        }),
        _ => near.vehicle,
    };
    Some(PlayerState {
        position: lerp3(a.position, b.position, t),
        heading: lerp_angle(a.heading, b.heading, t),
        velocity: lerp3(a.velocity, b.velocity, t),
        model: near.model,
        vehicle,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::werfesr::coop::wire::VehicleState;

    fn at_x(x: f32) -> PlayerState {
        PlayerState { position: [x, 0.0, 0.0], velocity: [10.0, 0.0, 0.0], heading: 350.0, ..PlayerState::default() }
    }

    /// Between two states the other player is where the line between them says; past the newest they move on
    /// along their speed, but not far; before the oldest they stay at the oldest.
    #[test]
    fn the_other_player_is_shown_between_their_states() {
        let now = Instant::now();
        let list = [(1000, now - Duration::from_millis(100), at_x(0.0)), (1100, now, PlayerState { heading: 10.0, ..at_x(1.0) })];
        let mid = interpolate(&list, now, Duration::from_millis(50)).unwrap();
        assert!((mid.position[0] - 0.5).abs() < 1e-3, "{mid:?}");
        // 350 -> 10 degrees goes through 0, not 180.
        assert!(mid.heading < 1.0 || mid.heading > 359.0, "{}", mid.heading);
        let ahead = interpolate(&list, now + Duration::from_millis(100), Duration::ZERO).unwrap();
        assert!((ahead.position[0] - 2.0).abs() < 1e-3, "{ahead:?}");
        let far = interpolate(&list, now + Duration::from_secs(5), Duration::ZERO).unwrap();
        assert!((far.position[0] - (1.0 + 10.0 * EXTRAPOLATE_AT_MOST.as_secs_f32())).abs() < 1e-3);
        let early = interpolate(&list, now, Duration::from_millis(500)).unwrap();
        assert_eq!(early.position[0], 0.0);
        assert!(interpolate(&[], now, Duration::ZERO).is_none());
    }

    /// A vehicle is turned the short way round; another model is not blended into the first.
    #[test]
    fn vehicles_are_blended_only_within_one_model() {
        let now = Instant::now();
        let car = |model, yaw| PlayerState {
            vehicle: Some(VehicleState { model, rotation: [0.0, 0.0, yaw], ..VehicleState::default() }),
            ..at_x(0.0)
        };
        let list = [(0, now - Duration::from_millis(100), car(1, 350.0)), (100, now, car(1, 30.0))];
        let v = interpolate(&list, now, Duration::from_millis(50)).unwrap().vehicle.unwrap();
        assert!((v.rotation[2] - 10.0).abs() < 1e-3, "{v:?}");
        let list = [(0, now - Duration::from_millis(100), car(1, 0.0)), (100, now, car(2, 0.0))];
        let v = interpolate(&list, now, Duration::from_millis(80)).unwrap().vehicle.unwrap();
        assert_eq!(v.model, 1);
    }

    /// A guest whose game closed without Bye is replaced by the next one who says Hello, once quiet.
    #[test]
    fn the_host_takes_a_new_guest_after_the_old_one_went_quiet() {
        let port = 46_000 + (std::process::id() % 1000) as u16;
        let host = Link::open(Mode::Host { port }).expect("host");
        let old = Link::open(Mode::Join { host: "127.0.0.1".into(), port }).expect("old guest");
        old.send(at_x(1.0));
        let until = Instant::now() + Duration::from_secs(5);
        while host.peer().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let first = host.peer().expect("the first guest");
        drop(old);
        // Quiet for the timeout, then a new guest.
        std::thread::sleep(PEER_TIMEOUT + Duration::from_millis(300));
        let new = Link::open(Mode::Join { host: "127.0.0.1".into(), port }).expect("new guest");
        new.send(at_x(7.0));
        let until = Instant::now() + Duration::from_secs(5);
        while host.latest().map(|r| r.state.position[0]) != Some(7.0) && Instant::now() < until {
            new.send(at_x(7.0));
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(host.latest().map(|r| r.state.position[0]), Some(7.0));
        assert_ne!(host.peer(), Some(first));
        assert_eq!(host.counts().1 >= 1, true);
        host.close();
        new.close();
    }

    #[test]
    fn modes_are_read_from_the_setting() {
        assert_eq!(Mode::parse("echo"), Some(Mode::Echo));
        assert_eq!(Mode::parse(" HOST "), Some(Mode::Host { port: DEFAULT_PORT }));
        assert_eq!(Mode::parse("host:9000"), Some(Mode::Host { port: 9000 }));
        assert_eq!(Mode::parse("join:26.1.2.3"), Some(Mode::Join { host: "26.1.2.3".into(), port: DEFAULT_PORT }));
        assert_eq!(Mode::parse("join:26.1.2.3:9000"), Some(Mode::Join { host: "26.1.2.3".into(), port: 9000 }));
        assert_eq!(Mode::parse("join:my-pc.local"), Some(Mode::Join { host: "my-pc.local".into(), port: DEFAULT_PORT }));
        for off in ["", "0", "off", "host:0", "host:x", "join:", "join:1.2.3.4:0", "joinx"] {
            assert_eq!(Mode::parse(off), None, "{off}");
        }
    }

    fn state(x: f32) -> PlayerState {
        PlayerState { position: [x, 2.0, 3.0], heading: 90.0, model: 7, ..PlayerState::default() }
    }

    fn wait_for(link: &Link, what: impl Fn(&Remote) -> bool) -> Remote {
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(r) = link.latest().filter(&what) {
                return r;
            }
            assert!(Instant::now() < until, "nothing came");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A host and a guest on this PC see each other's states; a stranger is not answered.
    #[test]
    fn a_host_and_a_guest_exchange_states() {
        let port = 47_000 + (std::process::id() % 1000) as u16;
        let host = Link::open(Mode::Host { port }).expect("host");
        let guest = Link::open(Mode::Join { host: "127.0.0.1".into(), port }).expect("guest");
        guest.send(state(1.0));
        let r = wait_for(&host, |r| r.state.position[0] == 1.0);
        assert_eq!(r.state, state(1.0));
        assert!(host.connected() && host.peer().is_some());
        host.send(state(5.0));
        wait_for(&guest, |r| r.state.position[0] == 5.0);
        // The host's clock reaches the guest once; a guest's clock is not taken by the host.
        host.send_clock(21, 30);
        guest.send_clock(3, 0);
        let until = Instant::now() + Duration::from_secs(5);
        let mut got = None;
        while got.is_none() && Instant::now() < until {
            got = guest.take_clock();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(got, Some((21, 30)));
        assert_eq!(guest.take_clock(), None);
        assert_eq!(host.take_clock(), None);
        // Later states replace earlier ones.
        guest.send(PlayerState {
            vehicle: Some(VehicleState { model: 9, ..VehicleState::default() }),
            ..state(2.0)
        });
        let r = wait_for(&host, |r| r.state.position[0] == 2.0);
        assert_eq!(r.state.vehicle.map(|v| v.model), Some(9));
        // A second guest is not the other player.
        let stranger = Link::open(Mode::Join { host: "127.0.0.1".into(), port }).expect("stranger");
        stranger.send(state(99.0));
        std::thread::sleep(Duration::from_millis(400));
        assert_ne!(host.latest().map(|r| r.state.position[0]), Some(99.0));
        // Bye: the guest is gone for the host.
        guest.close();
        let until = Instant::now() + Duration::from_secs(3);
        while host.connected() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!host.connected());
        host.close();
        stranger.close();
    }

    #[test]
    fn a_side_started_anew_is_heard_although_its_numbers_begin_again() {
        let port = 48_000 + (std::process::id() % 1000) as u16;
        let host = Link::open(Mode::Host { port }).expect("host");
        let guest = Link::open(Mode::Join { host: "127.0.0.1".into(), port }).expect("guest");
        guest.send(state(1.0));
        wait_for(&host, |r| r.state.position[0] == 1.0);
        // The numbers of a long game, then a crash: no Bye, and the same port again with numbers from 1.
        host.seq.store(100_000, Ordering::Relaxed);
        host.send(state(5.0));
        wait_for(&guest, |r| r.state.position[0] == 5.0);
        std::thread::sleep(PEER_TIMEOUT + Duration::from_millis(300));
        host.seq.store(0, Ordering::Relaxed);
        host.send(state(6.0));
        wait_for(&guest, |r| r.state.position[0] == 6.0);
        host.close();
        guest.close();
    }

    /// The echo mode hands this player's own state back a second later, to the side.
    #[test]
    fn echo_gives_ones_own_state_back_late_and_aside() {
        let link = Link::open(Mode::Echo).expect("echo");
        link.send(state(10.0));
        assert!(link.latest().is_none(), "not before the delay");
        std::thread::sleep(ECHO_DELAY + Duration::from_millis(50));
        let r = link.latest().expect("after the delay");
        assert_eq!(r.state.position[0], 10.0 + ECHO_SIDE);
        // Stays the latest until a newer one is due.
        assert_eq!(link.latest().map(|r| r.state.position[0]), Some(10.0 + ECHO_SIDE));
    }
}
