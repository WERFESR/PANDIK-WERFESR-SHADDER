//! WERFESR, opt-in (`LARP_DISCORD=1` and `LARP_DISCORD_APP_ID`): Discord Rich Presence.
//!
//! Discord shows "Playing <the application's name>" with two lines under it, written from what the title's
//! thread last read (`super::actions::status`: in a vehicle or on foot, on a bike, the speed, the character,
//! the clock; the wanted level; the cash). It talks only to the Discord client on this computer, over its
//! local pipe (`\\.\pipe\discord-ipc-N`, the client's documented RPC framing: op and length as two
//! little-endian u32, then JSON); nothing goes to the network from here. The application ID is the user's
//! own (made on Discord's developer site, its name being what "Playing" shows). Without Discord running it
//! tries again every 20 s; the activity is sent only when it changed, at most every 15 s (Discord's limit is
//! 5 updates in 20 s).

use std::io::{Read, Write};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Whether the presence is on (the title's thread then reads the player's state for it).
pub fn wanted() -> bool {
    app_id().is_some()
}

fn app_id() -> Option<&'static str> {
    static ID: OnceLock<Option<String>> = OnceLock::new();
    ID.get_or_init(|| {
        let on = std::env::var("LARP_DISCORD").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"));
        let id = std::env::var("LARP_DISCORD_APP_ID").unwrap_or_default().trim().to_owned();
        let valid = (15..=21).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
        if on && !valid {
            tracing::warn!("discord presence: LARP_DISCORD_APP_ID is not an application ID (15-21 digits); off");
        }
        (on && valid).then_some(id)
    })
    .as_deref()
}

/// Starts the presence thread, if it is on.
pub fn start() {
    let Some(id) = app_id() else { return };
    let spawned = std::thread::Builder::new().name("werfesr-discord".into()).spawn(move || run(id));
    match spawned {
        Ok(_) => tracing::info!("discord presence: on, waiting for the Discord client (LARP_DISCORD)"),
        Err(e) => tracing::warn!(error = %e, "discord presence: thread did not start"),
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn run(id: &'static str) {
    let started = unix_now();
    let mut told_missing = false;
    let mut nonce: u64 = 0;
    loop {
        if let Some(mut pipe) = connect(id) {
            told_missing = false;
            tracing::info!("discord presence: connected to the Discord client");
            let mut last = String::new();
            loop {
                let (details, state) = lines();
                let activity = activity_json(&details, &state, started);
                if activity != last {
                    nonce += 1;
                    let body = format!(
                        r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":{activity}}},"nonce":"{nonce}"}}"#,
                        std::process::id()
                    );
                    let answer = send(&mut pipe, 1, &body).and_then(|()| read_frame(&mut pipe));
                    let Ok((_, answer)) = answer else {
                        tracing::info!("discord presence: the Discord client closed the connection; trying again");
                        break;
                    };
                    let answer = String::from_utf8_lossy(&answer);
                    if answer.contains(r#""evt":"ERROR""#) {
                        tracing::warn!(answer = %answer, "discord presence: the client refused the status");
                    } else if last.is_empty() {
                        tracing::info!(details = %details, state = %state, "discord presence: status shown");
                    }
                    last = activity;
                }
                std::thread::sleep(Duration::from_secs(15));
            }
        } else if !told_missing {
            told_missing = true;
            tracing::info!("discord presence: no Discord client answering yet (tried again every 20 s)");
        }
        std::thread::sleep(Duration::from_secs(20));
    }
}

fn connect(id: &str) -> Option<std::fs::File> {
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        let Ok(mut pipe) = std::fs::OpenOptions::new().read(true).write(true).open(&path) else { continue };
        let hello = format!(r#"{{"v":1,"client_id":"{id}"}}"#);
        if send(&mut pipe, 0, &hello).is_err() {
            continue;
        }
        match read_frame(&mut pipe) {
            // 1: the READY answer. 2: closed (an unknown application ID, for one).
            Ok((1, _)) => return Some(pipe),
            Ok((op, body)) => {
                tracing::warn!(op, body = %String::from_utf8_lossy(&body), "discord presence: the client refused the handshake");
                return None;
            }
            Err(_) => continue,
        }
    }
    None
}

fn send(pipe: &mut std::fs::File, op: u32, json: &str) -> std::io::Result<()> {
    let mut frame = Vec::with_capacity(8 + json.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(json.len() as u32).to_le_bytes());
    frame.extend_from_slice(json.as_bytes());
    pipe.write_all(&frame)?;
    pipe.flush()
}

fn read_frame(pipe: &mut std::fs::File) -> std::io::Result<(u32, Vec<u8>)> {
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head)?;
    let op = u32::from_le_bytes(head[..4].try_into().unwrap_or_default());
    let len = u32::from_le_bytes(head[4..].try_into().unwrap_or_default()) as usize;
    if len > 1 << 20 {
        return Err(std::io::Error::other("frame too long"));
    }
    let mut body = vec![0u8; len];
    pipe.read_exact(&mut body)?;
    Ok((op, body))
}

/// The two lines under "Playing", from the title's state.
fn lines() -> (String, String) {
    let Some(st) = super::actions::status() else {
        // Without the WERFESR menu's hook (LARP_WERFESR_MENU) nothing is read from the title.
        let first = if super::actions::on() { "Oyun açılıyor" } else { "Leonida'da" };
        return (first.into(), "PANDİK port".into());
    };
    if st.loading {
        return ("Yükleniyor".into(), "PANDİK port".into());
    }
    let speed = st.speed_kmh.round() as i32;
    let doing = if st.in_vehicle && st.on_bike {
        if speed >= 5 { format!("Motorla gidiyor · {speed} km/s") } else { "Motorun üstünde".into() }
    } else if st.in_vehicle {
        if speed >= 5 { format!("Araç sürüyor · {speed} km/s") } else { "Araçta bekliyor".into() }
    } else if speed >= 14 {
        "Koşuyor".into()
    } else if speed >= 3 {
        "Yürüyor".into()
    } else {
        "Etrafta takılıyor".into()
    };
    let details = match character(st.model) {
        Some(name) => format!("{name} · {doing}"),
        None => doing,
    };
    let mut parts = Vec::new();
    let wanted = super::actions::wanted();
    if wanted > 0 {
        let stars = wanted.clamp(1, 5) as usize;
        parts.push(format!("{}{} aranıyor", "★".repeat(stars), "☆".repeat(5 - stars)));
    } else if wanted == 0 {
        parts.push("Aranmıyor".into());
    }
    if st.hour >= 0 && st.minute >= 0 {
        parts.push(format!("Saat {:02}:{:02}", st.hour, st.minute));
    }
    if let Some(cash) = super::money::cash() {
        parts.push(format!("${}", thousands(cash)));
    }
    let state = if parts.is_empty() { "PANDİK port".into() } else { parts.join(" · ") };
    (details, state)
}

/// Jason or Lucia, by the player's model key.
fn character(model: u64) -> Option<&'static str> {
    if model == 0 {
        return None;
    }
    static KEYS: OnceLock<Vec<(u64, &'static str)>> = OnceLock::new();
    let keys = KEYS.get_or_init(|| {
        let mut v = Vec::new();
        for (names, who) in [
            (["player_jason", "jason", "ig_jason", "cs_jason", "jason_duval"], "Jason"),
            (["player_lucia", "lucia", "ig_lucia", "cs_lucia", "lucia_caminos"], "Lucia"),
        ] {
            for n in names {
                v.push((super::actions::model_key(n), who));
            }
        }
        v
    });
    keys.iter().find(|(k, _)| *k == model).map(|(_, who)| *who)
}

fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

fn activity_json(details: &str, state: &str, started: u64) -> String {
    let image = std::env::var("LARP_DISCORD_IMAGE").unwrap_or_else(|_| "gta6".into());
    format!(
        r#"{{"details":"{}","state":"{}","timestamps":{{"start":{started}}},"assets":{{"large_image":"{}","large_text":"GTA VI · PANDİK port"}}}}"#,
        esc(&clip(details)),
        esc(&clip(state)),
        esc(image.trim())
    )
}

/// Discord takes 2 to 128 characters a line.
fn clip(s: &str) -> String {
    let mut t: String = s.chars().take(128).collect();
    while t.chars().count() < 2 {
        t.push(' ');
    }
    t
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_uses_dots() {
        assert_eq!(thousands(6070), "6.070");
        assert_eq!(thousands(475), "475");
        assert_eq!(thousands(1_234_567), "1.234.567");
    }

    #[test]
    fn json_is_escaped_and_lines_clipped() {
        let j = activity_json("a\"b", "x", 5);
        assert!(j.contains(r#""details":"a\"b""#));
        assert!(j.contains(r#""state":"x ""#));
        assert_eq!(clip(&"é".repeat(200)).chars().count(), 128);
    }
}
