//! What the player's friends see of the game in Discord (`LARP_DISCORD=1` and `LARP_DISCORD_APP_ID`): on foot or in a vehicle, how fast, as whom, the
//! stars and the game's clock.
//!
//! From the Port's `werfesr/presence.rs`. It talks to the Discord program on this PC only, through its own pipe (`\\.\pipe\discord-ipc-N`: the kind and
//! the length of each message, then its JSON), and says something only when it changed, every 15 seconds at the most. The application is one the player
//! made on Discord's page for developers; its name is what stands behind "Playing".
use std::fs::File;
use std::io::{self, Read, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::trainer::{self, pandik};

/// The application's number, if this is on.
fn application() -> Option<String> {
    let set = |name: &str| std::env::var(name).unwrap_or_default().trim().to_owned();
    if set("LARP_DISCORD") != "1" {
        return None;
    }
    let id = set("LARP_DISCORD_APP_ID");
    let good = (15..=21).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
    if !good {
        tracing::warn!("Discord: off, for its application's number (LARP_DISCORD_APP_ID) is not 15 to 21 digits");
    }
    good.then_some(id)
}

/// Begins to tell, if it is on.
pub(crate) fn begin() {
    let Some(id) = application() else { return };
    pandik::always_say();
    let picture = std::env::var("LARP_DISCORD_IMAGE").ok().filter(|p| !p.trim().is_empty()).unwrap_or_else(|| "gta6".into());
    match std::thread::Builder::new().name("pandik-discord".into()).spawn(move || run(&id, &picture)) {
        Ok(_) => tracing::info!("Discord: on"),
        Err(e) => tracing::warn!("Discord: off: {e}"),
    }
}

fn run(id: &str, picture: &str) {
    let began = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (mut missing_told, mut number) = (false, 0u64);
    loop {
        if let Some(mut pipe) = connect(id) {
            missing_told = false;
            tracing::info!("Discord: connected");
            let mut last = String::new();
            loop {
                let now = activity(&said(trainer::ready(), pandik::status_kept()), picture, began);
                if now != last {
                    number += 1;
                    let body = format!(r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":{now}}},"nonce":"{number}"}}"#, std::process::id());
                    let Ok((_, answer)) = send(&mut pipe, 1, &body).and_then(|()| receive(&mut pipe)) else {
                        tracing::info!("Discord: closed; looked for again");
                        break;
                    };
                    let answer = String::from_utf8_lossy(&answer);
                    if answer.contains(r#""evt":"ERROR""#) {
                        tracing::warn!("Discord: refused: {answer}");
                    } else if last.is_empty() {
                        tracing::info!("Discord: shown");
                    }
                    last = now;
                }
                std::thread::sleep(Duration::from_secs(15));
            }
        } else if !missing_told {
            missing_told = true;
            tracing::info!("Discord: does not run, or does not answer; looked for every 20 seconds");
        }
        std::thread::sleep(Duration::from_secs(20));
    }
}

fn connect(id: &str) -> Option<File> {
    for n in 0..10 {
        let Ok(mut pipe) = File::options().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")) else { continue };
        if send(&mut pipe, 0, &format!(r#"{{"v":1,"client_id":"{id}"}}"#)).is_err() {
            continue;
        }
        match receive(&mut pipe) {
            Ok((1, _)) => return Some(pipe),
            Ok((_, why)) => {
                tracing::warn!("Discord: refused: {}", String::from_utf8_lossy(&why));
                return None;
            }
            Err(_) => {}
        }
    }
    None
}

fn send(pipe: &mut impl Write, kind: u32, json: &str) -> io::Result<()> {
    let message = [&kind.to_le_bytes()[..], &(json.len() as u32).to_le_bytes(), json.as_bytes()].concat();
    pipe.write_all(&message)?;
    pipe.flush()
}

fn receive(pipe: &mut impl Read) -> io::Result<(u32, Vec<u8>)> {
    let (mut kind, mut long) = ([0; 4], [0; 4]);
    pipe.read_exact(&mut kind)?;
    pipe.read_exact(&mut long)?;
    let long = u32::from_le_bytes(long) as usize;
    if long > 1 << 20 {
        return Err(io::Error::other("a message too long"));
    }
    let mut body = vec![0; long];
    pipe.read_exact(&mut body)?;
    Ok((u32::from_le_bytes(kind), body))
}

const OURS: &str = "PANDİK port";

/// The two lines.
fn said(world: bool, now: Option<pandik::Status>) -> [String; 2] {
    let Some(now) = now else { return [if world { "Oyun açılıyor" } else { "Leonida'da" }.into(), OURS.into()] };
    if now.loading {
        return ["Yükleniyor".into(), OURS.into()];
    }
    let fast = now.kmh.round() as i32;
    let doing = match (now.in_vehicle, now.on_bike) {
        (true, true) if fast >= 5 => format!("Motorla gidiyor · {fast} km/s"),
        (true, true) => "Motorun üstünde".into(),
        (true, false) if fast >= 5 => format!("Araç sürüyor · {fast} km/s"),
        (true, false) => "Araçta bekliyor".into(),
        _ if fast >= 14 => "Koşuyor".into(),
        _ if fast >= 3 => "Yürüyor".into(),
        _ => "Etrafta takılıyor".into(),
    };
    let first = who(now.model).map_or_else(|| doing.clone(), |who| format!("{who} · {doing}"));
    let stars = now.stars.min(5) as usize;
    let mut second = if stars == 0 { "Aranmıyor".into() } else { format!("{}{} aranıyor", "★".repeat(stars), "☆".repeat(5 - stars)) };
    if let Some([h, m]) = now.clock {
        second.push_str(&format!(" · Saat {h:02}:{m:02}"));
    }
    [first, second]
}

/// Jason or Lucia, by the model.
fn who(model: u64) -> Option<&'static str> {
    const JASON: [&str; 5] = ["player_jason", "jason", "ig_jason", "cs_jason", "jason_duval"];
    const LUCIA: [&str; 5] = ["player_lucia", "lucia", "ig_lucia", "cs_lucia", "lucia_caminos"];
    let one_of = |names: &[&str]| model != 0 && names.iter().any(|name| pandik::model_key(name) == model);
    one_of(&JASON).then_some("Jason").or_else(|| one_of(&LUCIA).then_some("Lucia"))
}

fn activity([first, second]: &[String; 2], picture: &str, began: u64) -> String {
    format!(
        r#"{{"details":"{}","state":"{}","timestamps":{{"start":{began}}},"assets":{{"large_image":"{}","large_text":"GTA VI · {OURS}"}}}}"#,
        plain(first),
        plain(second),
        plain(picture.trim())
    )
}

/// A text as JSON has it, with the 2 to 128 letters Discord takes.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().chain(std::iter::repeat_n(' ', 2_usize.saturating_sub(text.chars().count()))).take(128) {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_say_how_the_player_is() {
        let now = pandik::Status { in_vehicle: true, kmh: 83.6, model: pandik::model_key("player_lucia"), stars: 2, clock: Some([7, 5]), ..Default::default() };
        assert_eq!(said(true, Some(now)), ["Lucia · Araç sürüyor · 84 km/s", "★★☆☆☆ aranıyor · Saat 07:05"]);
        let now = pandik::Status { kmh: 5.0, ..Default::default() };
        assert_eq!(said(true, Some(now)), ["Yürüyor", "Aranmıyor"]);
        assert_eq!(said(false, None)[1], OURS);
    }

    #[test]
    fn a_text_is_json_and_not_too_long() {
        let j = activity(&["a\"b\\".into(), "x".into()], "gta6", 5);
        assert!(j.contains(r#""details":"a\"b\\""#) && j.contains(r#""state":"x ""#), "{j}");
        assert_eq!(plain(&"é".repeat(200)).chars().count(), 128);
    }

    #[test]
    fn a_message_comes_back_as_it_went() {
        let mut pipe = Vec::new();
        send(&mut pipe, 1, "{}").unwrap();
        assert_eq!(receive(&mut &pipe[..]).unwrap(), (1, b"{}".to_vec()));
        assert!(receive(&mut &pipe[..9]).is_err());
    }
}
