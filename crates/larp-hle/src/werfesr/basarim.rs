//! WERFESR (opt-in, `LARP_ACHIEVEMENTS=1`): the title's own achievement unlocks, as it sends them.
//!
//! The title's Xbox services library (linked into the executable) reports achievement progress with
//! an HTTP call through `libHttpClient.GDK.dll`: a URL under `achievements.xboxlive.com` and a JSON
//! body naming each achievement's id and `percentComplete`. The three calls that set those are
//! wrapped here ([`wrap`], at import binding): each passes on to the real export unchanged, and an
//! achievements call's body is read on the way. The player is offline, so the call itself fails
//! later; what matters is that the title built it. An unlock (100%) is kept in
//! `data\<title>\basarimlar.txt` (`id<TAB>percent<TAB>unix time`), which the launcher reads.

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

static SET_URL: AtomicUsize = AtomicUsize::new(0);
static BODY_STRING: AtomicUsize = AtomicUsize::new(0);
static BODY_BYTES: AtomicUsize = AtomicUsize::new(0);
/// HTTP calls whose URL is an achievements one, by handle.
static CALLS: Mutex<Option<HashMap<usize, String>>> = Mutex::new(None);
/// URLs logged so far (the first ones, to learn what the title calls).
static LOGGED: AtomicU32 = AtomicU32::new(0);

type SetUrl = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> i32;
type SetBodyString = unsafe extern "C" fn(*mut c_void, *const c_char) -> i32;
type SetBodyBytes = unsafe extern "C" fn(*mut c_void, *const u8, u32) -> i32;

pub fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_ACHIEVEMENTS").is_ok_and(|v| v.trim() == "1"))
}

/// Our function in place of `dll!name` (whose real address is `real`), or `None` to bind the real one.
pub fn wrap(dll: &str, name: &str, real: usize) -> Option<usize> {
    if !enabled() || !dll.eq_ignore_ascii_case("libhttpclient.gdk.dll") || real == 0 {
        return None;
    }
    let ours = match name {
        "HCHttpCallRequestSetUrl" => {
            SET_URL.store(real, Relaxed);
            set_url as usize
        }
        "HCHttpCallRequestSetRequestBodyString" => {
            BODY_STRING.store(real, Relaxed);
            set_body_string as usize
        }
        "HCHttpCallRequestSetRequestBodyBytes" => {
            BODY_BYTES.store(real, Relaxed);
            set_body_bytes as usize
        }
        _ => return None,
    };
    tracing::info!(name, "achievements: the title's {name} is watched (LARP_ACHIEVEMENTS)");
    Some(ours)
}

/// The URL without its query and with any `xuid(...)` taken out (the log needs no user id).
fn shown(url: &str) -> String {
    let base = url.split('?').next().unwrap_or(url);
    let mut out = String::with_capacity(base.len());
    let mut rest = base;
    while let Some(at) = rest.find("xuid(") {
        out.push_str(&rest[..at]);
        out.push_str("xuid(...)");
        rest = rest[at..].find(')').map_or("", |end| &rest[at + end + 1..]);
    }
    out.push_str(rest);
    out
}

unsafe extern "C" fn set_url(call: *mut c_void, method: *const c_char, url: *const c_char) -> i32 {
    // SAFETY: the title's terminated strings (null checked), alive through its call.
    let (m, u) = unsafe {
        (
            if method.is_null() { String::new() } else { CStr::from_ptr(method).to_string_lossy().into_owned() },
            if url.is_null() { String::new() } else { CStr::from_ptr(url).to_string_lossy().into_owned() },
        )
    };
    let achievements = u.to_ascii_lowercase().contains("achievements");
    if achievements || LOGGED.fetch_add(1, Relaxed) < 40 {
        tracing::info!(method = %m, url = %shown(&u), achievements, "achievements: the title makes an HTTP call");
    }
    {
        let mut calls = CALLS.lock().unwrap_or_else(|e| e.into_inner());
        let calls = calls.get_or_insert_with(HashMap::new);
        if achievements {
            calls.insert(call as usize, shown(&u));
        } else {
            // A freed call's address used again for another one: its body is not an achievement's.
            calls.remove(&(call as usize));
        }
    }
    let real = SET_URL.load(Relaxed);
    // SAFETY: the real export, called as the title called ours.
    unsafe { std::mem::transmute::<usize, SetUrl>(real)(call, method, url) }
}

unsafe extern "C" fn set_body_string(call: *mut c_void, body: *const c_char) -> i32 {
    if !body.is_null() {
        // SAFETY: the title's terminated string, alive through its call.
        let text = unsafe { CStr::from_ptr(body) }.to_string_lossy();
        seen_body(call as usize, &text);
    }
    let real = BODY_STRING.load(Relaxed);
    // SAFETY: the real export, called as the title called ours.
    unsafe { std::mem::transmute::<usize, SetBodyString>(real)(call, body) }
}

unsafe extern "C" fn set_body_bytes(call: *mut c_void, bytes: *const u8, size: u32) -> i32 {
    if !bytes.is_null() && size > 0 && size < 1 << 20 {
        // SAFETY: the title's buffer of `size` bytes, alive through its call.
        let text = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(bytes, size as usize) }).into_owned();
        seen_body(call as usize, &text);
    }
    let real = BODY_BYTES.load(Relaxed);
    // SAFETY: the real export, called as the title called ours.
    unsafe { std::mem::transmute::<usize, SetBodyBytes>(real)(call, bytes, size) }
}

fn seen_body(call: usize, body: &str) {
    let url = CALLS.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|calls| calls.remove(&call));
    let Some(url) = url else { return };
    let shortened: String = body.chars().take(800).collect();
    tracing::info!(url = %url, body = %shortened, "achievements: the title reports progress");
    for (id, percent) in progress(body) {
        record(&id, percent);
    }
}

/// `(id, percentComplete)` of each achievement an XSAPI update body names:
/// `{"achievements":[{"id":"12","percentComplete":100}, ...]}`.
pub(crate) fn progress(body: &str) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(at) = rest.find("\"id\"") {
        rest = &rest[at + 4..];
        let value = rest.trim_start_matches([' ', ':', '\t']);
        let id: String = value.trim_start_matches('"').chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        let end = rest.find('}').unwrap_or(rest.len());
        let object = &rest[..end];
        let percent = object
            .find("percentComplete")
            .map(|p| &object[p + "percentComplete".len()..])
            .map(|v| v.trim_start_matches(['"', ' ', ':', '\t']).chars().take_while(char::is_ascii_digit).collect::<String>())
            .and_then(|digits| digits.parse::<u32>().ok());
        if let (false, Some(percent)) = (id.is_empty(), percent) {
            out.push((id, percent.min(100)));
        }
    }
    out
}

/// Hands the record to a thread of ours: the title reports on its own thread, and opening and
/// writing the file there took 20 ms on average, up to 51 ms, on a busy hard disk (2026-12-21).
fn record(id: &str, percent: u32) {
    use std::sync::{OnceLock, mpsc};
    static KEEPER: OnceLock<Option<mpsc::Sender<(String, u32)>>> = OnceLock::new();
    let keeper = KEEPER.get_or_init(|| {
        let (send, records) = mpsc::channel::<(String, u32)>();
        std::thread::Builder::new()
            .name("werfesr-basarim".into())
            .spawn(move || records.into_iter().for_each(|(id, percent)| keep(&id, percent)))
            .ok()?;
        Some(send)
    });
    let sent = keeper.as_ref().is_some_and(|k| k.send((id.to_owned(), percent)).is_ok());
    if !sent {
        keep(id, percent);
    }
}

fn keep(id: &str, percent: u32) {
    let storage = crate::runtime::title().storage;
    let Some(dir) = storage.parent() else { return };
    let path = dir.join("basarimlar.txt");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let line = format!("{id}\t{percent}\t{now}\n");
    match std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| f.write_all(line.as_bytes())) {
        Ok(()) => tracing::info!(id, percent, "achievements: kept in basarimlar.txt"),
        Err(error) => tracing::warn!(%error, "achievements: basarimlar.txt could not be written"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_update_body() {
        let body = r#"{"action":"PROGRESSUPDATE","serviceConfigId":"abc","titleId":1,"userId":"2","achievements":[{"id":"12","percentComplete":100},{"id":"3","percentComplete":40}]}"#;
        assert_eq!(progress(body), vec![("12".to_owned(), 100), ("3".to_owned(), 40)]);
        assert!(progress("{}").is_empty());
    }

    #[test]
    fn hides_the_user_id() {
        assert_eq!(
            shown("https://achievements.xboxlive.com/users/xuid(2533274800000000)/achievements/abc/update?x=1"),
            "https://achievements.xboxlive.com/users/xuid(...)/achievements/abc/update"
        );
    }
}
