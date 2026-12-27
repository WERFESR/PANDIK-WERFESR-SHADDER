//! The options of the player's file, the pages they stand on, the ready-made levels and the keys, for a launcher (PANDIK): `tequila-native schema`.
//! The same form as the port's `GTA6.exe schema`, so that one launcher reads both.

/// A JSON string.
fn text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// All of them, on one line.
pub fn json() -> String {
    use larp_game::settings::{Page, SETTINGS, When};
    let settings: Vec<String> = SETTINGS
        .iter()
        .map(|s| {
            let choices: Vec<String> = s.choices.iter().map(|c| text(c.text)).collect();
            let when = match s.when {
                When::Now => "now".to_owned(),
                When::Reset => "reset".to_owned(),
                When::Start(why) => format!("start: {why}"),
            };
            format!(
                "{{\"key\":{},\"page\":{},\"label\":{},\"about\":{},\"choices\":[{}],\"when\":{},\"env\":{},{}}}",
                text(s.key),
                text(match s.page {
                    Page::Picture => "picture",
                    Page::Untested => "untested",
                }),
                text(s.label),
                text(s.about),
                choices.join(","),
                text(&when),
                s.env.map_or("null".to_owned(), text),
                larp_game::panel::words_of(s.key, s.choices.iter().map(|c| c.text))
            )
        })
        .collect();
    format!(
        "{{\"settings_file\":\"settings.ini\",\"sections\":{{\"picture\":\"[picture]\",\"untested\":\"[untested]\"}},\"settings\":[{}],{},\"controls\":{}}}",
        settings.join(","),
        larp_game::panel::sheets_and_levels(),
        tequila_input::mnk::launcher_schema_json()
    )
}
