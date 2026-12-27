//! `tequila shaders <game>` (PANDIK): how much of what the game draws with is ready for this card, and making the rest without starting the game.
//! The same work as a start's ([`super::Native::go`]), with the same files, for a launcher's button.
//!
//! It says what it does in lines of their own, as the port's `GTA6.exe shaders` does: `STEP <name>`, `MAKING <done>/<total>` (the game's shaders become
//! programs of the PC), `PROGRESS <there>/<of> <made> <done>/<work>` (the pipelines), and last `STATE <JSON>`.

use std::cell::Cell;
use std::io::{BufRead, BufReader, Write as _};

use super::prepare::{Far, Job};
use super::*;

#[derive(clap::Args)]
pub(crate) struct Shaders {
    /// The game's executable.
    game: PathBuf,
    /// Make what is missing. Without it, only say what there is.
    #[arg(long)]
    prepare: bool,
    /// Compile all of it again, whatever is there.
    #[arg(long, requires = "prepare")]
    again: bool,
    /// Look at every pipeline, also where a note says that nothing is missing.
    #[arg(long)]
    closely: bool,
    /// Stop, keeping what is made, once this file is there.
    #[arg(long, value_name = "FILE")]
    stop: Option<PathBuf>,
}

/// Whose name says that one is at work: the game must not be started meanwhile (the launcher looks).
const AT_WORK: &str = "Local\\PANDIK-native-shader";
/// For which card everything was looked at last, how many pipelines there were, and how many of them were missing.
const NOTE: &str = "looked.txt";
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;

fn line(text: std::fmt::Arguments) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
}

/// Held until the process ends; `None` if another one is at work.
fn alone() -> Option<()> {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    let name: Vec<u16> = AT_WORK.encode_utf16().chain([0]).collect();
    // SAFETY: a name that ends with zero; the handle stays open on purpose.
    unsafe {
        let mutex = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        (!mutex.is_null() && GetLastError() != ERROR_ALREADY_EXISTS).then_some(())
    }
}

/// How things are.
#[derive(Clone, Debug, Default, PartialEq)]
struct State {
    word: &'static str,
    ended: bool,
    listed: u32,
    missing: u32,
    card: String,
    made_with: Option<String>,
    /// Whether the rest is being made behind the last game right now.
    behind: bool,
    /// Whether the pack is an earlier version's: the game runs with it, and the next preparing changes what is another in it.
    older: bool,
}

/// The name of a card and its driver's version, out of what [`card::ask`] says.
fn name_and_driver(card: &str) -> (&str, &str) {
    let (name, rest) = card.split_once(", driver ").unwrap_or((card, ""));
    (name, rest.split(',').next().unwrap_or_default())
}

/// How it is called when so many of so many are missing: the word the port uses.
fn word(listed: u32, missing: u32) -> &'static str {
    match missing {
        0 if listed > 0 => "ready",
        0 => "nothing",
        n if n >= listed => "nothing",
        n if n <= (listed / 50).max(100) => "small",
        _ => "not_ready",
    }
}

impl State {
    fn json(&self) -> String {
        let text = |s: &str| format!("\"{}\"", s.replace(['"', '\\'], ""));
        let (name, driver) = name_and_driver(&self.card);
        let made_with = self.made_with.as_deref().map(|card| name_and_driver(card).1);
        format!(
            "{{\"state\":{},\"ended\":{},\"listed\":{},\"ready\":{},\"missing\":{},\"more_known\":0,\"refused\":0,\"blobs\":{},\"behind\":{},\"adapter\":{},\
             \"driver\":{},\"made_with\":{},\"same_driver\":{},\"same_engine\":{},\"same_settings\":true}}",
            text(self.word),
            self.ended,
            self.listed,
            self.listed.saturating_sub(self.missing),
            self.missing,
            self.listed.saturating_sub(self.missing),
            self.behind,
            text(name),
            text(driver),
            made_with.map_or("null".to_owned(), text),
            made_with.is_none_or(|with| with == driver),
            !self.older,
        )
    }

    fn say(&self) {
        line(format_args!("STATE {}", self.json()));
    }
}

/// What the last look wrote down.
fn read_note(folder: &Path) -> Option<(String, u32, u32)> {
    let text = std::fs::read_to_string(folder.join(NOTE)).ok()?;
    let mut lines = text.lines();
    Some((lines.next()?.to_owned(), lines.next()?.parse().ok()?, lines.next()?.parse().ok()?))
}

fn write_note(folder: &Path, card: &str, listed: u32, missing: u32) {
    let _ = put(&folder.join(NOTE), format!("{card}\n{listed}\n{missing}\n").as_bytes());
}

/// Removes what was compiled for any card, and what says that nothing is missing. The lists of what to compile stay.
fn forget_compiled(folder: &Path, cache: &Path) -> std::io::Result<usize> {
    // (The names: `native/`'s `render/prepare.rs`, `gone_from`.)
    let ours = |name: &str| {
        let numbered = |of: &str| name.starts_with(of) && name.ends_with(".bin");
        numbered("ready-") || numbered("finished-") || ["pipelines.bin", "pipelines.list"].contains(&name)
    };
    let _ = std::fs::remove_file(folder.join(prepare::DONE));
    let mut n = 0;
    let kept = match std::fs::read_dir(cache.join("pipelines").join("pc")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        kept => kept?,
    };
    for file in kept.flatten().filter(|file| file.file_name().to_str().is_some_and(ours)) {
        std::fs::remove_file(file.path())?;
        n += 1;
    }
    Ok(n)
}

pub(crate) fn shaders(asked: &Shaders) -> Result<()> {
    let beside = std::env::current_exe()?.parent().context("the folder of tequila.exe")?.to_owned();
    let folder = beside.join("native");
    let config = larp_core::Config::load()?;
    let title = asked.game.parent().context("the game's folder")?;
    let settings = crate::translate::settings_path(&config, &[title.to_owned()]);
    let menu = settings.with_file_name("menu_style.ini");
    let named = |variable: &str, file: &Path, key: &str| std::env::var(variable).ok().filter(|v| !v.trim().is_empty()).or_else(|| kept(file, key));
    let threads = threads(named("LARP_PRELOAD_JOBS", &menu, "preload_workers").as_deref());
    let cvv = is_on(named("LARP_CVV", &settings, "nvapi_cvv").as_deref());
    let own = std::env::var_os("LARP_LOG_FILE").map(PathBuf::from).filter(|log| log.is_absolute());
    let log = log_beside(own.as_deref().unwrap_or(&settings.with_file_name("logs").join("tequila.log")));
    let logs = Logs { log: log.with_file_name(format!("{}-pipelines.log", log.file_stem().unwrap_or_default().to_string_lossy())), said_here: false };
    std::fs::create_dir_all(logs.log.parent().context("the log's folder")?)?;
    let run = Run { game: &asked.game, series_s: false, stream_budget: None, card_budget: None, arguments: &[] };
    let native = Native { run: &run, title, beside: &beside, folder: &folder, logs: &logs, config: &config, threads, cvv };
    // What a start hands to the program that compiles, for that one takes it from this process.
    let mut around = Command::new(&asked.game);
    native.around(&mut around);
    for (name, value) in around.get_envs() {
        // SAFETY: only this thread runs yet that reads or writes the environment.
        unsafe { value.map(|value| std::env::set_var(name, value)) };
    }
    native.shaders(asked)
}

impl Native<'_> {
    fn shaders(&self, asked: &Shaders) -> Result<()> {
        let (game, folder) = (self.run.game, self.folder);
        let program = folder.join(PROGRAM);
        line(format_args!("STEP look"));
        if runs(&program) {
            bail!("the game is running");
        }
        let build = blake3::hash(&std::fs::read(game).with_context(|| format!("reading {}", game.display()))?).to_hex();
        if build.as_str() != BUILD {
            bail!("this is another version of the game than the native program is for (its BLAKE3 is {build})");
        }
        let card = card::ask(self.cvv)?;
        let made_for = format!("{build} {}", card::kind(&card));
        let by = made_by(card::kind(&card));
        let source = making::Source { build: &made_for, by: &by };
        let job = Job { program: program.clone(), threads: self.threads, log: Some(self.logs.log.clone()), card: card.clone(), cache: self.config.cache_dir.clone() };
        let stopped = || asked.stop.as_deref().is_some_and(Path::exists);
        if !asked.prepare {
            self.look(&source, &job, asked.closely, &stopped)?.say();
            return Ok(());
        }
        if alone().is_none() {
            bail!("shaders are being prepared by another process already");
        }
        prepare::stop_later(folder);
        self.lay_out(&job)?;
        if !self.convert(&source, &stopped)? {
            State { word: "nothing", card, ..State::default() }.say();
            return Ok(());
        }
        self.make_program(&program)?;
        if asked.again {
            println!("native         {} files of what was compiled are gone: all of it is made again", forget_compiled(folder, &job.cache)?);
        }
        if let Some(why) = job.no_room() {
            bail!("{why}");
        }
        line(format_args!("STEP make"));
        let (last, said) = (Cell::new(Far::default()), Cell::new(None::<Instant>));
        let whole = job.compile(BELOW_NORMAL_PRIORITY_CLASS, &|far| {
            last.set(far);
            if far.missing > 0 && said.get().is_none_or(|then| then.elapsed() >= Duration::from_secs(1)) {
                said.set(Some(Instant::now()));
                line(format_args!("PROGRESS {}/{} {} {}/{}", far.looked - far.missing + far.made, far.looked, far.made, far.done, far.work));
            }
            !stopped()
        })?;
        let Far { looked, missing, made, .. } = last.get();
        // (It knows of nothing missing until it has looked at all.)
        let left = if whole { 0 } else if missing == 0 { looked } else { missing - made.min(missing) };
        write_note(folder, &card, looked, left);
        let word = if whole { "ready" } else { word(looked, left.max(1)) };
        State { word, ended: whole || !stopped(), listed: looked, missing: left, made_with: Some(card.clone()), card, behind: false, older: false }.say();
        Ok(())
    }

    /// The programs beside the pack, as every start puts them there.
    fn lay_out(&self, job: &Job) -> Result<()> {
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32");
        std::fs::create_dir_all(self.folder).with_context(|| format!("making {}", self.folder.display()))?;
        room_for(self.folder, PROGRAMS, "its programs")?;
        parts::write(self.folder, parts::PARTS)?;
        parts::runtime(self.folder, self.beside)?;
        parts::cpp_runtime(self.folder, self.title, &system)?;
        make_list(self.folder, self.run.game, &list::lists_in(&job.cache.join("pipelines")));
        Ok(())
    }

    /// Has `render.pack` made if it is missing or another maker's. Whether it is there then; not when the player stopped it.
    fn convert(&self, source: &making::Source, stopped: &dyn Fn() -> bool) -> Result<bool> {
        use std::os::windows::process::CommandExt;
        let missing = making::missing(self.folder, source, &making::STEPS);
        if missing.is_empty() {
            return Ok(true);
        }
        making::can(self.folder, source, &missing)?;
        line(format_args!("STEP programs"));
        let mut other = Command::new(std::env::current_exe()?);
        other.arg("native-make").args([self.run.game, self.folder]).args([source.build, source.by]).env_remove("LARP_LOG_FILE");
        other.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
        let mut other = other.spawn().context("starting the program that converts the game's shaders")?;
        let bound = follow::Bound::new(&other)?;
        let out = other.stdout.take().context("what it says")?;
        let why = std::thread::scope(|scope| {
            let reader = scope.spawn(move || {
                let (mut why, mut said) = (None, None::<Instant>);
                for text in BufReader::new(out).lines().map_while(Result::ok) {
                    if let Some((done, total)) = window::step_of(&text) {
                        if total > 0 && (done == total || said.is_none_or(|then| then.elapsed() >= Duration::from_secs(1))) {
                            said = Some(Instant::now());
                            line(format_args!("MAKING {done}/{total}"));
                        }
                    } else if let Some(told) = text.strip_prefix(window::FAILED) {
                        why = Some(told.to_owned());
                    }
                }
                why
            });
            while !reader.is_finished() {
                if stopped() {
                    bound.end();
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            reader.join().ok().flatten()
        });
        let ended = other.wait()?;
        if stopped() {
            return Ok(false);
        }
        if !ended.success() {
            bail!("the game's shaders were not converted: {}", why.unwrap_or_else(|| ended.to_string()));
        }
        Ok(true)
    }

    /// What there is, without making anything but the few pipelines that are begun before the looking is stopped.
    fn look(&self, source: &making::Source, job: &Job, closely: bool, stopped: &dyn Fn() -> bool) -> Result<State> {
        let card = job.card.clone();
        let note = read_note(self.folder);
        let nothing = State { word: "nothing", ended: true, card: card.clone(), ..State::default() };
        let missing = making::missing(self.folder, source, &making::STEPS);
        if !missing.is_empty() && !making::will_do(self.folder, source, &making::STEPS) {
            return Ok(nothing);
        }
        let older = !missing.is_empty();
        let made_with = note.as_ref().map(|note| note.0.clone());
        let (listed, missing) = note.as_ref().map_or((0, 0), |note| (note.1, note.2));
        let known = State { word: "unchecked", listed, missing, made_with, older, ..nothing };
        if prepare::works_behind(self.folder) {
            return Ok(State { word: "small", behind: true, ..known });
        }
        if known.made_with.as_ref().is_some_and(|with| name_and_driver(with) != name_and_driver(&card)) {
            return Ok(State { word: "driver", missing: listed, ..known });
        }
        // (The game runs with a pack of an earlier version; what is changed in it is made again first, and its pipelines with it.)
        if older {
            return Ok(known);
        }
        if job.is_done() && !closely && listed > 0 {
            return Ok(State { word: "ready", missing: 0, ..known });
        }
        if job.no_room().is_some() {
            return Ok(known);
        }
        self.lay_out(job)?;
        self.make_program(&job.program)?;
        let last = Cell::new(Far::default());
        let whole = job.compile(BELOW_NORMAL_PRIORITY_CLASS, &|far| {
            last.set(far);
            far.missing == 0 && !stopped()
        })?;
        if !whole && stopped() {
            return Ok(State { ended: false, ..known });
        }
        let Far { looked, missing, made, .. } = last.get();
        let left = if whole { 0 } else { missing.saturating_sub(made).max(1) };
        write_note(self.folder, &card, looked, left);
        Ok(State { word: word(looked, left), listed: looked, missing: left, made_with: Some(card), ..known })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Scratch;
    use super::*;

    #[test]
    fn the_state_is_one_line_of_json_the_launcher_reads() {
        let card = "Card \"1\", driver 32.0.16.1, programs for amd-64".to_owned();
        let state = State { word: "small", ended: true, listed: 10, missing: 4, made_with: Some(card.clone()), card, behind: false, older: false };
        let said = state.json();
        assert!(said.starts_with("{\"state\":\"small\",\"ended\":true,\"listed\":10,\"ready\":6,\"missing\":4,") && !said.contains('\n'), "{said}");
        assert!(said.contains("\"adapter\":\"Card 1\",\"driver\":\"32.0.16.1\",\"made_with\":\"32.0.16.1\",\"same_driver\":true"), "{said}");
        let other = State { made_with: Some("Card 1, driver 31.0, programs for amd-64".into()), ..state };
        assert!(other.json().contains("\"made_with\":\"31.0\",\"same_driver\":false"));
        assert!(State::default().json().contains("\"made_with\":null,\"same_driver\":true,\"same_engine\":true"));
        assert!(State { older: true, ..State::default() }.json().contains("\"same_engine\":false"));
    }

    #[test]
    fn the_words_are_the_ports() {
        assert_eq!([word(0, 0), word(9, 9), word(140_000, 2000), word(140_000, 40_000), word(500, 100), word(500, 0)], ["nothing", "nothing", "small", "not_ready", "small", "ready"]);
    }

    #[test]
    fn a_note_is_read_as_written_and_all_again_keeps_the_lists() {
        let at = Scratch::new("ready");
        assert_eq!(read_note(&at.0), None);
        write_note(&at.0, "Card 1, driver 3", 7, 2);
        assert_eq!(read_note(&at.0), Some(("Card 1, driver 3".into(), 7, 2)));
        let pc = at.0.join("pipelines").join("pc");
        assert_eq!(forget_compiled(&at.0, &at.0).unwrap(), 0);
        std::fs::create_dir_all(&pc).unwrap();
        let all = ["ready-1.bin", "finished-2.bin", "pipelines.bin", "pipelines.list", "created.bin", "drawn.bin", "places.bin"];
        all.iter().for_each(|name| std::fs::write(pc.join(name), b"x").unwrap());
        std::fs::write(at.0.join(prepare::DONE), b"x").unwrap();
        assert_eq!(forget_compiled(&at.0, &at.0).unwrap(), 4);
        assert!(!at.0.join(prepare::DONE).exists());
        assert_eq!(all.map(|name| pc.join(name).exists()), [false, false, false, false, true, true, true]);
    }
}
