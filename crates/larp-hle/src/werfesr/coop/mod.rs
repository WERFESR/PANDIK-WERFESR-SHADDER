//! WERFESR co-op: two players in one open world (`docs/werfesr-coop.md`). Off unless `LARP_COOP` names a
//! mode (`options.ini` `coop`); with it off nothing here runs.
//!
//! The link (`net`), what it carries (`wire`) and the title's side (`world`: the other player on foot and in
//! their vehicle, the host's time of day).

pub mod net;
pub mod wire;
pub mod world;

/// The mode `LARP_COOP` asks for (read once); `None`: co-op off.
pub fn mode() -> Option<net::Mode> {
    static MODE: std::sync::OnceLock<Option<net::Mode>> = std::sync::OnceLock::new();
    MODE.get_or_init(|| std::env::var("LARP_COOP").ok().as_deref().and_then(net::Mode::parse)).clone()
}

/// Whether co-op is on for this run.
pub fn on() -> bool {
    mode().is_some()
}
