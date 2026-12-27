//! The title's own cheats, entered as their D-pad codes: the menu queues a code and the input layer
//! (`modules::gameinput`) adds its presses to the pad the title reads, one direction at a time, the way a
//! player types it during play. Nothing of the title is changed: it sees a pad.
//!
//! Names and codes: the title's cheat names (its build 1.0.2.1) with their D-pad codes, as the GTA6
//! trainer from unknowncheats lists them (`cheat.*` rows). The title takes a code only while the player
//! controls a character, and a cheat it has not unlocked may be refused. A cheat entered marks the save
//! as cheated (the title's own flag).

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A group of the menu's cheat pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Money,
    Player,
    Weapons,
    Vehicle,
    World,
    Cars,
}

pub const GROUPS: [(Group, &str); 6] = [
    (Group::Money, "Para"),
    (Group::Player, "Oyuncu: zirh, odak, dusme hasari"),
    (Group::Weapons, "Silah ve mermi"),
    (Group::Vehicle, "Arac: tamir, nitro, guc"),
    (Group::World, "Dunya: saat, hava, eglence"),
    (Group::Cars, "Hile araclari (oyunun kendi listesi)"),
];

#[derive(Debug, PartialEq)]
pub struct Cheat {
    pub group: Group,
    pub label: &'static str,
    /// The title's name of the cheat.
    pub name: &'static str,
    /// U, D, L, R.
    pub code: &'static str,
}

const fn c(group: Group, label: &'static str, name: &'static str, code: &'static str) -> Cheat {
    Cheat { group, label, name, code }
}

pub const CHEATS: &[Cheat] = &[
    c(Group::Money, "+250.000 $", "playercash", "URDLULDR"),
    c(Group::Player, "Zirh", "playerbodyarmor", "DULUUUUUDD"),
    c(Group::Player, "Parasut", "playerparachute", "RULURULUR"),
    c(Group::Player, "Odak hic bitmesin", "playerspecialinfinite", "DUUDUDUDUR"),
    c(Group::Player, "Dusme hasari yok", "playerinvinciblefall", "DUUUUUUUD"),
    c(Group::Player, "Sarhos (sen ve partnerin)", "playerdrunk", "ULRUULRULR"),
    c(Group::Player, "Aranmayi artir", "playerwanted", "LDRDURU"),
    c(Group::Player, "Polis takibini (heat) artir", "playerheat", "LDRDUDU"),
    c(Group::Weapons, "Tum mermiler full", "playerammoall", "DURDLLUUDL"),
    c(Group::Weapons, "Sinirsiz mermi", "playerammoinfinite", "DURDLLUDDD"),
    c(Group::Weapons, "Sinirsiz mermi, sarjor degistirme yok", "playerammoinfinitebottomless", "DURDLLUDDU"),
    c(Group::Weapons, "Yanici mermi", "playerammoincendiary", "DURDLDURDD"),
    c(Group::Weapons, "Tum patlayici silahlar", "playergrenades", "RULURULUL"),
    c(Group::Weapons, "Patlayan pompali", "playerboomstick", "DURDLDURDL"),
    c(Group::Weapons, "Roketatar", "playerrocketlauncher", "RULURULUU"),
    c(Group::Weapons, "Super guc: vurdugun ucar", "playerultraforce", "DULLRDDUD"),
    c(Group::Vehicle, "Araci tamir et", "vehiclerepair", "RDDRDRRD"),
    c(Group::Vehicle, "Sinirsiz nitro ve yakit", "vehicleboostinfinite", "RDDRDRRL"),
    c(Group::Vehicle, "Arac gucu: carptigin ucar", "vehicleultraforce", "DULLRDLUD"),
    c(Group::World, "Saati ileri al", "worldtimeset", "DRUDRUU"),
    c(Group::World, "Saati durdur", "worldtimestop", "DRUDRUL"),
    c(Group::World, "Havayi degistir", "worldweather", "DRUDRUR"),
    c(Group::World, "Patlayan siseler", "worldboombottles", "DULLRDDUL"),
    c(Group::World, "Patlayan toplar", "worldextremesports", "DULLRDDUR"),
    c(Group::Cars, "Interstate Ambulans", "vehiclespawnambulance", "LURDLRRR"),
    c(Group::Cars, "Airboat 09", "vehiclespawnairboat", "LURDLDUR"),
    c(Group::Cars, "Bravado Banshee", "vehiclespawnbanshee", "LURDLRUL"),
    c(Group::Cars, "Tuff BMX", "vehiclespawnbmx", "LURDLLUR"),
    c(Group::Cars, "Maibatsu Boomazoom (scooter)", "vehiclespawnmobilityscooter", "LURDLLUL"),
    c(Group::Cars, "Nagasaki Carbon RS", "vehiclespawncarbonrs", "LURDLLUU"),
    c(Group::Cars, "'65 Vapid Dominator", "vehiclespawndominatorclassic", "LURDLRLR"),
    c(Group::Cars, "Progen Emerus", "vehiclespawnemerus", "LURDLRUR"),
    c(Group::Cars, "Sisme flamingo", "vehiclespawnflamingotube", "LURDLDUD"),
    c(Group::Cars, "MTL Pumper (itfaiye)", "vehiclespawnfiretruck", "LURDLRRU"),
    c(Group::Cars, "Vapid Stanier G2 Taksi", "vehiclespawnstanierg2", "LURDLRRL"),
    c(Group::Cars, "Hauners P-996 LAZER (jet)", "vehiclespawnp996lazer", "LURDLUUD"),
    c(Group::Cars, "HVY Bulldozer", "vehiclespawnbulldozer", "LURDLRRD"),
    c(Group::Cars, "Lapwing Mallard (ucak)", "vehiclespawnmallard", "LURDLUUU"),
    c(Group::Cars, "Brimstone Golfer (golf arabasi)", "vehiclespawngolfcart", "LURDLRUD"),
    c(Group::Cars, "Hauners Rhino (tank)", "vehiclespawnrhinotank", "LURDLRLU"),
    c(Group::Cars, "Maibatsu Sanchez (kros)", "vehiclespawnsanchez", "LURDLLRU"),
    c(Group::Cars, "Nagasaki Sea Sparrow (helikopter)", "vehiclespawnseasparrow", "LURDLUUR"),
    c(Group::Cars, "Speeder 700 GT (tekne)", "vehiclespawnspeeder700gt", "LURDLDUU"),
    c(Group::Cars, "Truffade Thrax", "vehiclespawnthrax", "LURDLRUU"),
    c(Group::Cars, "Western Zombie Bobber (motor)", "vehiclespawnzombiebobber", "LURDLLUD"),
];

pub fn in_group(group: Group) -> impl Iterator<Item = &'static Cheat> {
    CHEATS.iter().filter(move |c| c.group == group)
}

/// How long a direction is held, and the gap after it.
const PRESS: Duration = Duration::from_millis(120);
const GAP: Duration = Duration::from_millis(100);
/// Before a code: the menu's own button is let go first.
const LEAD: Duration = Duration::from_millis(350);
/// Codes waiting at most (a fifth press is refused).
const QUEUE: usize = 4;

struct Playing {
    code: &'static str,
    started: Instant,
}

struct Player {
    now: Option<Playing>,
    waiting: VecDeque<&'static str>,
}

static PLAYER: Mutex<Player> = Mutex::new(Player { now: None, waiting: VecDeque::new() });

fn lock() -> std::sync::MutexGuard<'static, Player> {
    PLAYER.lock().unwrap_or_else(|e| e.into_inner())
}

/// Queues `cheat`'s code; false when the queue is full.
pub fn play(cheat: &'static Cheat) -> bool {
    play_code(cheat.code, 1)
}

/// Queues `code` `times` times (at most the queue's room); false when none fit.
pub fn play_code(code: &'static str, times: usize) -> bool {
    let mut p = lock();
    let room = QUEUE.saturating_sub(p.waiting.len() + usize::from(p.now.is_some()));
    if room == 0 {
        return false;
    }
    for _ in 0..times.min(room) {
        p.waiting.push_back(code);
    }
    tracing::info!(code, times = times.min(room), "werfesr menu   hile kodu sirada");
    true
}

/// Codes still to be entered, the one being entered included.
pub fn busy() -> usize {
    let p = lock();
    p.waiting.len() + usize::from(p.now.is_some())
}

/// The D-pad direction to hold now (`b'U'`, `b'D'`, `b'L'`, `b'R'`), read by the input layer at each poll.
pub fn dpad() -> Option<u8> {
    let mut p = lock();
    if p.now.is_none() {
        let code = p.waiting.pop_front()?;
        p.now = Some(Playing { code, started: Instant::now() });
    }
    let playing = p.now.as_ref()?;
    match at(playing.code, playing.started.elapsed()) {
        Step::Hold(direction) => Some(direction),
        Step::Rest => None,
        Step::Done => {
            tracing::info!(code = playing.code, "werfesr menu   hile kodu basildi");
            p.now = None;
            None
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Hold(u8),
    Rest,
    Done,
}

/// What a code asks of the pad `since` its start: a direction held, nothing, or the end.
fn at(code: &str, since: Duration) -> Step {
    let Some(in_code) = since.checked_sub(LEAD) else { return Step::Rest };
    let step = (PRESS + GAP).as_millis();
    let index = (in_code.as_millis() / step) as usize;
    match code.as_bytes().get(index) {
        None => Step::Done,
        Some(&d) if in_code.as_millis() % step < PRESS.as_millis() => Step::Hold(d),
        Some(_) => Step::Rest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_each_direction_pressed_then_let_go() {
        let ms = Duration::from_millis;
        assert_eq!(at("URD", ms(0)), Step::Rest);
        assert_eq!(at("URD", LEAD), Step::Hold(b'U'));
        assert_eq!(at("URD", LEAD + PRESS), Step::Rest);
        assert_eq!(at("URD", LEAD + PRESS + GAP), Step::Hold(b'R'));
        assert_eq!(at("URD", LEAD + (PRESS + GAP) * 2 + ms(5)), Step::Hold(b'D'));
        assert_eq!(at("URD", LEAD + (PRESS + GAP) * 3), Step::Done);
    }

    #[test]
    fn every_code_is_directions_only_and_every_name_once() {
        let mut names = std::collections::HashSet::new();
        for c in CHEATS {
            assert!(c.code.len() >= 7 && c.code.bytes().all(|b| b"UDLR".contains(&b)), "{}", c.name);
            assert!(names.insert(c.name), "{}", c.name);
        }
        for (g, _) in GROUPS {
            assert!(in_group(g).count() > 0);
        }
    }
}
