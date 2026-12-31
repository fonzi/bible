//! Reading aloud with the desktop's own voices (speech-dispatcher, through
//! its `spd-say` command), for any translation, verse by verse.
//!
//! Nothing is sent anywhere: speech-dispatcher speaks on this computer.
//! When it isn't installed, Bible says so and the button stays away.

use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// A voice speech-dispatcher offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    pub name: String,
    /// "en", "en-US", "es"
    pub language: String,
    pub variant: String,
}

impl Voice {
    /// "English (en-US), female1"
    pub fn label(&self) -> String {
        let v = if self.variant.is_empty() || self.variant == "none" { String::new() } else { format!(", {}", self.variant) };
        format!("{} ({}){v}", self.name, self.language)
    }
}

/// How to read: speed (-100 slowest to 100 fastest, 0 as is), a voice by
/// name or none for the language's own, and the text's language.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Way {
    pub rate: i32,
    pub voice: String,
    pub language: String,
}

/// The speech program: spd-say, or in tests a stand-in. Where there's none
/// (a Flatpak hasn't it), this app does what's asked of it here: see [`say`].
fn program() -> Command {
    #[cfg(test)]
    if let Some(p) = tests::STAND_IN.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Command::new(p);
    }
    if !has_program() {
        if let Ok(me) = std::env::current_exe() {
            let mut c = Command::new(me);
            c.arg(SAY);
            return c;
        }
    }
    Command::new("spd-say")
}

fn has_program() -> bool {
    gtk::glib::find_program_in_path("spd-say").is_some()
}

/// Whether the desktop can read aloud here.
pub fn available() -> bool {
    has_program() || socket().exists()
}

/// `bible-app --say …` speaks as `spd-say …` does.
pub const SAY: &str = "--say";

/// Where speech-dispatcher listens. (Its folder is shared with the Flatpak.)
fn socket() -> std::path::PathBuf {
    gtk::glib::user_runtime_dir().join("speech-dispatcher/speechd.sock")
}

/// What spd-say does with the arguments used here (-w -e -r -l -y, -L, -S), in
/// speech-dispatcher's own words (SSIP). False: it couldn't.
pub fn say(args: &[String]) -> bool {
    let mut text = String::new();
    if !args.iter().any(|a| a == "-L" || a == "-S") && std::io::Read::read_to_string(&mut std::io::stdin(), &mut text).is_err() {
        return false;
    }
    match say_at(&socket(), args, &text) {
        Ok(out) => {
            print!("{out}");
            true
        }
        Err(e) => {
            eprintln!("speech: {e}");
            false
        }
    }
}

/// A conversation with speech-dispatcher.
struct Talk<S: std::io::Read + Write> {
    line: std::io::BufReader<S>,
}

impl<S: std::io::Read + Write> Talk<S> {
    fn send(&mut self, what: &str) -> std::io::Result<()> {
        self.line.get_mut().write_all(what.as_bytes())
    }

    /// An answer: lines of "250-…", and a last one, "250 …".
    fn hear(&mut self) -> std::io::Result<(String, Vec<String>)> {
        use std::io::{BufRead, Error};
        let mut rows = vec![];
        loop {
            let mut l = String::new();
            if self.line.read_line(&mut l)? == 0 {
                return Err(Error::other("it hung up"));
            }
            let l = l.trim_end();
            match (l.get(..3), l.get(3..4)) {
                (Some(code), Some("-")) if code.bytes().all(|b| b.is_ascii_digit()) => rows.push(l[4..].to_string()),
                (Some(code), _) if code.bytes().all(|b| b.is_ascii_digit()) => return Ok((code.to_string(), rows)),
                _ => return Err(Error::other(format!("it said {l:?}"))),
            }
        }
    }

    fn ask(&mut self, what: &str) -> std::io::Result<(String, Vec<String>)> {
        // (one command a line, whatever a voice is called)
        self.send(&format!("{}\r\n", what.replace(['\r', '\n'], " ")))?;
        self.hear()
    }

    /// The same, for what has to work.
    fn must(&mut self, what: &str) -> std::io::Result<Vec<String>> {
        match self.ask(what)? {
            (code, rows) if code.starts_with('2') => Ok(rows),
            (code, _) => Err(std::io::Error::other(format!("{what}: {code}"))),
        }
    }
}

fn say_at(at: &std::path::Path, args: &[String], text: &str) -> std::io::Result<String> {
    #[cfg(unix)]
    let line = std::os::unix::net::UnixStream::connect(at)?;
    #[cfg(not(unix))]
    let line = std::net::TcpStream::connect(at.to_string_lossy().as_ref())?;
    let mut it = Talk { line: std::io::BufReader::new(line) };
    it.must("SET SELF CLIENT_NAME bible:bible-app:main")?;
    if args.iter().any(|a| a == "-S") {
        return it.must("STOP ALL").map(|_| String::new());
    }
    if args.iter().any(|a| a == "-L") {
        return Ok(it.must("LIST SYNTHESIS_VOICES")?.iter().map(|r| format!("{}\n", r.replace('\t', " "))).collect());
    }
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).filter(|v| !v.is_empty());
    for (flag, name) in [("-r", "RATE"), ("-l", "LANGUAGE"), ("-y", "SYNTHESIS_VOICE")] {
        if let Some(v) = value(flag) {
            // (a voice it hasn't got: it speaks with another)
            it.ask(&format!("SET SELF {name} {v}"))?;
        }
    }
    it.must("SET SELF NOTIFICATION END ON")?;
    it.must("SET SELF NOTIFICATION CANCEL ON")?;
    it.must("SPEAK")?;
    // (a dot alone ends the text: a line that starts with one gets another)
    for l in text.lines() {
        it.send(&format!("{}{l}\r\n", if l.starts_with('.') { "." } else { "" }))?;
    }
    it.must(".")?;
    // until it's said: 702 is the end, 703 stopped
    loop {
        if matches!(it.hear()?.0.as_str(), "702" | "703") {
            return Ok(String::new());
        }
    }
}

/// Asks the voice to be quiet, and doesn't let the asking go on: with no
/// speech service to talk to, `spd-say -S` never ends and keeps a whole core
/// busy, long after the app has closed.
fn hush(most: std::time::Duration) {
    let Ok(mut c) = program().arg("-S").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return };
    let since = std::time::Instant::now();
    while since.elapsed() < most {
        if !matches!(c.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = c.kill();
    let _ = c.wait();
}

/// The voices in `spd-say -L` output: a heading line, then
/// "NAME LANGUAGE VARIANT" a line.
pub fn parse_voices(text: &str) -> Vec<Voice> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("NAME"))
        .filter_map(|l| {
            let mut parts = l.split_whitespace().collect::<Vec<_>>();
            if parts.len() < 2 {
                return None;
            }
            // names can have spaces; the language and variant are the last two
            let variant = if parts.len() >= 3 { parts.pop().unwrap_or_default().to_string() } else { String::new() };
            let language = parts.pop()?.to_string();
            Some(Voice { name: parts.join(" "), language, variant })
        })
        .collect()
}

/// The voices this computer has.
pub fn voices() -> Vec<Voice> {
    match program().arg("-L").output() {
        Ok(o) if o.status.success() => parse_voices(&String::from_utf8_lossy(&o.stdout)),
        _ => vec![],
    }
}

/// The voices to choose from, each once. eSpeak lists every voice again in a
/// hundred timbres ("English (America)+Adam"): those are left out, but for the
/// one you've picked already. The languages you read come first.
pub fn to_choose(all: Vec<Voice>, picked: &str, reads: &[String]) -> Vec<Voice> {
    let mut seen = std::collections::HashSet::new();
    let mut v: Vec<Voice> = all.into_iter().filter(|v| (!v.name.contains('+') || v.name == picked) && seen.insert(v.name.to_lowercase())).collect();
    let tongue = |l: &str| l.split(['-', '_']).next().unwrap_or(l).to_lowercase();
    let at = |v: &Voice| reads.iter().position(|r| tongue(r) == tongue(&v.language)).unwrap_or(usize::MAX);
    v.sort_by_cached_key(|v| (at(v), v.name.to_lowercase()));
    v
}

/// The arguments for one verse: wait until it's spoken, read the text from
/// standard input (so a verse can never pass as an option).
pub fn args(way: &Way) -> Vec<String> {
    let mut a = vec!["-w".to_string(), "-e".into(), "-r".into(), way.rate.clamp(-100, 100).to_string()];
    if !way.language.is_empty() {
        a.push("-l".into());
        a.push(way.language.clone());
    }
    if !way.voice.is_empty() {
        a.push("-y".into());
        a.push(way.voice.clone());
    }
    a
}

/// A verse as it should be heard: one line, no notes in brackets, no
/// pilcrows or stray marks.
pub fn speakable(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            '¶' | '*' | '†' => {}
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The longest a verse can take to be read, even slowly: a second for every
/// six letters, and never under twenty seconds.
pub fn longest(text: &str) -> std::time::Duration {
    std::time::Duration::from_secs((text.chars().count() as u64 / 6).max(20))
}

/// What `speak` says when the voice couldn't read: not a verse, not the end.
pub const FAILED: u16 = u16::MAX;

/// Reads verses one after another, on a thread of its own.
#[derive(Default)]
pub struct Speaker {
    /// the reading now: set to stop it (each reading has its own)
    stop: std::cell::RefCell<Arc<AtomicBool>>,
    child: Arc<Mutex<Option<Child>>>,
    busy: Arc<AtomicBool>,
}

impl Speaker {
    pub fn new() -> Speaker {
        Speaker::default()
    }

    pub fn is_speaking(&self) -> bool {
        self.busy.load(Ordering::Relaxed)
    }

    /// Reads `verses` in order. `on` hears each verse number as it starts,
    /// then 0 when the reading ends, or [`FAILED`] if the voice can't read,
    /// on the main loop.
    pub fn speak(&self, verses: Vec<(u16, String)>, way: Way, on: impl Fn(u16) + 'static) {
        self.stop();
        let (stop, child, busy) = (Arc::new(AtomicBool::new(false)), self.child.clone(), self.busy.clone());
        *self.stop.borrow_mut() = stop.clone();
        busy.store(true, Ordering::Relaxed);
        let (tx, rx) = std::sync::mpsc::channel::<u16>();
        let stopped = stop.clone();
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
            loop {
                // stopped: what was still on its way isn't told any more
                if stopped.load(Ordering::Relaxed) {
                    return gtk::glib::ControlFlow::Break;
                }
                match rx.try_recv() {
                    Ok(v @ (0 | FAILED)) => {
                        on(v);
                        return gtk::glib::ControlFlow::Break;
                    }
                    Ok(v) => on(v),
                    Err(std::sync::mpsc::TryRecvError::Empty) => return gtk::glib::ControlFlow::Continue,
                    // stopped: the thread has gone without a word
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return gtk::glib::ControlFlow::Break,
                }
            }
        });
        std::thread::spawn(move || {
            let mut end = 0;
            for (v, text) in verses {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let text = speakable(&text);
                if text.is_empty() {
                    continue;
                }
                let _ = tx.send(v);
                let Ok(mut c) = program().args(args(&way)).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
                    end = FAILED;
                    break;
                };
                if let Some(mut i) = c.stdin.take() {
                    let _ = i.write_all(text.as_bytes());
                }
                *child.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
                // wait, a little at a time, so Stop is quick; a voice that
                // never finishes (no sound on this computer) ends the reading
                let started = std::time::Instant::now();
                let cap = longest(&text);
                let stuck;
                loop {
                    if started.elapsed() > cap {
                        if let Some(mut c) = child.lock().unwrap_or_else(|e| e.into_inner()).take() {
                            let _ = c.kill();
                            let _ = c.wait();
                        }
                        stuck = true;
                        break;
                    }
                    let mut g = child.lock().unwrap_or_else(|e| e.into_inner());
                    match g.as_mut().map(|c| c.try_wait()) {
                        Some(Ok(None)) => {}
                        done => {
                            // it says so when it can't speak (None: stopped)
                            stuck = done.is_some_and(|r| !r.is_ok_and(|s| s.is_some_and(|s| s.success())));
                            *g = None;
                            break;
                        }
                    }
                    drop(g);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                if stuck {
                    end = FAILED;
                    break;
                }
            }
            // the end of the reading, unless it was stopped
            if !stop.load(Ordering::Relaxed) {
                busy.store(false, Ordering::Relaxed);
                let _ = tx.send(end);
            }
        });
    }

    /// Stops reading, mid-verse.
    pub fn stop(&self) {
        let was = self.busy.swap(false, Ordering::Relaxed);
        self.stop.borrow().store(true, Ordering::Relaxed);
        if let Some(mut c) = self.child.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if was {
            // the voice may still be finishing the words it was given
            // (on its own thread: never keep the window waiting on it)
            std::thread::spawn(|| hush(std::time::Duration::from_secs(3)));
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// a stand-in for spd-say, for the tests that read aloud
    pub(crate) static STAND_IN: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);
    #[cfg(unix)]
    pub(crate) static ONE: Mutex<()> = Mutex::new(());

    /// A script that writes what it was asked to read, then waits `secs`.
    #[cfg(unix)]
    fn stand_in(secs: u32) -> (std::path::PathBuf, std::path::PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("bible-speech-{}-{secs}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let said = d.join("said.txt");
        let _ = std::fs::remove_file(&said);
        let script = d.join("spd-say");
        std::fs::write(
            &script,
            format!("#!/bin/sh\nif [ \"$1\" = -L ]; then printf '  NAME LANGUAGE VARIANT\\n  English en none\\n'; exit 0; fi\n[ \"$1\" = -S ] && exit 0\necho \"$@\" >> {0}\ncat >> {0}\necho >> {0}\nsleep {secs}\n", said.display()),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (script, said)
    }

    #[cfg(unix)]
    fn wait_for(what: impl Fn() -> bool) -> bool {
        for _ in 0..300 {
            if what() {
                return true;
            }
            crate::testutil::pump();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }

    #[cfg(unix)]
    #[test]
    fn each_verse_is_read_in_turn_and_the_end_is_told() {
        crate::testutil::gtk_test(|| {
            let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
            let (script, said) = stand_in(0);
            *STAND_IN.lock().unwrap() = Some(script);
            assert_eq!(voices(), [Voice { name: "English".into(), language: "en".into(), variant: "none".into() }]);
            let s = Speaker::new();
            let heard = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
            let h = heard.clone();
            s.speak(
                vec![(1, "In the beginning [Or, at first] God".into()), (2, "¶ ".into()), (3, "Jesus wept.".into())],
                Way { rate: 10, ..Way::default() },
                move |v| h.borrow_mut().push(v),
            );
            assert!(s.is_speaking());
            assert!(wait_for(|| heard.borrow().last() == Some(&0)), "the end is told: {:?}", heard.borrow());
            assert_eq!(*heard.borrow(), [1, 3, 0], "a verse with nothing to say is passed over");
            assert!(!s.is_speaking());
            let text = std::fs::read_to_string(&said).unwrap();
            assert!(text.contains("-w -e -r 10\nIn the beginning God\n"), "{text}");
            assert!(text.contains("Jesus wept."));
            *STAND_IN.lock().unwrap() = None;
        });
    }

    #[cfg(unix)]
    #[test]
    fn a_voice_that_cant_speak_says_so_and_a_stop_is_silent() {
        crate::testutil::gtk_test(|| {
            let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
            let heard = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
            let verses = || vec![(1, "In the beginning".to_string()), (2, "And the earth".to_string())];
            for p in ["/bin/false", "/nowhere/spd-say"] {
                *STAND_IN.lock().unwrap() = Some(p.into());
                heard.borrow_mut().clear();
                let s = Speaker::new();
                let h = heard.clone();
                s.speak(verses(), Way::default(), move |v| h.borrow_mut().push(v));
                assert!(wait_for(|| heard.borrow().last() == Some(&FAILED)), "{p}: {:?}", heard.borrow());
                assert_eq!(*heard.borrow(), [1, FAILED], "it doesn't go on to the next verse");
                assert!(!s.is_speaking());
            }
            // stopped at once: no verse is told after that
            *STAND_IN.lock().unwrap() = Some(stand_in(30).0);
            heard.borrow_mut().clear();
            let s = Speaker::new();
            let h = heard.clone();
            s.speak(verses(), Way::default(), move |v| h.borrow_mut().push(v));
            std::thread::sleep(std::time::Duration::from_millis(60));
            s.stop();
            wait_for(|| false);
            assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
            *STAND_IN.lock().unwrap() = None;
        });
    }

    #[cfg(unix)]
    #[test]
    fn stop_ends_the_verse_being_read() {
        crate::testutil::gtk_test(|| {
            let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
            let (script, said) = stand_in(30);
            *STAND_IN.lock().unwrap() = Some(script);
            let s = Speaker::new();
            let heard = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
            let h = heard.clone();
            s.speak(vec![(1, "In the beginning".into()), (2, "And the earth".into())], Way::default(), move |v| h.borrow_mut().push(v));
            assert!(wait_for(|| std::fs::read_to_string(&said).is_ok_and(|t| t.contains("In the beginning"))));
            let started = std::time::Instant::now();
            s.stop();
            assert!(started.elapsed().as_secs() < 5, "stopping doesn't wait for the verse");
            assert!(!s.is_speaking());
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(!std::fs::read_to_string(&said).unwrap().contains("And the earth"), "the next verse isn't read");
            *STAND_IN.lock().unwrap() = None;
        });
    }

    /// The owner: "there's a bunch of duplicates".
    #[test]
    fn each_voice_is_offered_once_yours_first() {
        let v = |name: &str, language: &str| Voice { name: name.into(), language: language.into(), variant: "none".into() };
        let all = || vec![v("Afrikaans", "af"), v("Afrikaans+Adam", "af"), v("English (America)", "en-US"), v("English (America)+Adam", "en-US"), v("English (America)+Andy", "en-US"), v("English (America)", "en"), v("Spanish (Spain)", "es")];
        let names = |v: Vec<Voice>| v.into_iter().map(|v| v.name).collect::<Vec<_>>();
        assert_eq!(names(to_choose(all(), "", &["en".into(), "es".into()])), ["English (America)", "Spanish (Spain)", "Afrikaans"]);
        assert_eq!(names(to_choose(all(), "English (America)+Andy", &["es".into()])), ["Spanish (Spain)", "Afrikaans", "English (America)", "English (America)+Andy"], "the one you've picked stays");
    }

    #[test]
    fn voices_are_read_from_the_list() {
        let out = "     NAME                LANGUAGE          VARIANT\n     English (America)   en-US             none\n  Spanish   es    female1\n\n";
        let v = parse_voices(out);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], Voice { name: "English (America)".into(), language: "en-US".into(), variant: "none".into() });
        assert_eq!(v[0].label(), "English (America) (en-US)");
        assert_eq!(v[1].label(), "Spanish (es), female1");
    }

    #[test]
    fn a_verse_is_read_from_standard_input_at_the_chosen_speed() {
        let a = args(&Way { rate: 250, voice: "Spanish".into(), language: "es".into() });
        assert_eq!(a, ["-w", "-e", "-r", "100", "-l", "es", "-y", "Spanish"]);
        assert_eq!(args(&Way::default()), ["-w", "-e", "-r", "0"]);
    }

    #[test]
    fn verses_are_spoken_without_their_marks() {
        assert_eq!(speakable("¶ In the beginning [Or, at first] God  created\nthe heaven."), "In the beginning God created the heaven.");
        assert_eq!(speakable("Jesus wept.*"), "Jesus wept.");
    }

    #[test]
    fn a_verse_that_never_ends_is_given_up_on() {
        assert_eq!(longest("Jesus wept.").as_secs(), 20);
        assert_eq!(longest(&"a".repeat(600)).as_secs(), 100);
    }

    /// Two of these ran at full speed for over an hour after the tests.
    #[cfg(unix)]
    #[test]
    fn a_stop_that_never_ends_is_ended() {
        use std::os::unix::fs::PermissionsExt;
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join(format!("bible-hush-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (script, pid) = (d.join("spd-say"), d.join("pid"));
        std::fs::write(&script, format!("#!/bin/sh\necho $$ > {}\nexec sleep 600\n", pid.display())).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        *STAND_IN.lock().unwrap() = Some(script);
        hush(std::time::Duration::from_millis(600));
        *STAND_IN.lock().unwrap() = None;
        let pid = std::fs::read_to_string(&pid).unwrap();
        assert!(!std::path::Path::new("/proc").join(pid.trim()).exists(), "still running: {pid}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_real_list_reads_too() {
        // spd-say 0.12's own output
        let out = "                     NAME                 LANGUAGE                  VARIANT\n                Afrikaans                       af                     none\n           Afrikaans+Adam                       af                     Adam\n";
        let v = parse_voices(out);
        assert_eq!(v.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["Afrikaans", "Afrikaans+Adam"]);
        assert_eq!(v[1].variant, "Adam");
    }

    #[test]
    fn stopping_when_nothing_is_read_is_fine() {
        let s = Speaker::new();
        assert!(!s.is_speaking());
        s.stop();
        assert!(!s.is_speaking());
    }

    /// The owner's Flatpak: "speech-dispatcher, which isn't installed here". It
    /// was; spd-say wasn't. What we say to it ourselves, against one that
    /// answers as it does.
    #[test]
    #[cfg(unix)]
    fn without_spd_say_the_app_speaks_to_the_desktop_itself() {
        use std::io::{BufRead, BufReader};
        let d = std::env::temp_dir().join(format!("ssip{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let at = d.join("speechd.sock");
        let door = std::os::unix::net::UnixListener::bind(&at).unwrap();
        let heard = Arc::new(Mutex::new(vec![]));
        let h = heard.clone();
        std::thread::spawn(move || {
            for c in door.incoming().flatten() {
                let mut out = c.try_clone().unwrap();
                let mut speaking = false;
                for l in BufReader::new(c).lines().map_while(Result::ok) {
                    let l = l.trim_end().to_string();
                    h.lock().unwrap().push(l.clone());
                    let back = match l.as_str() {
                        "." if speaking => "225-7\r\n225 OK MESSAGE QUEUED\r\n701-7\r\n701-1\r\n701 BEGIN\r\n702-7\r\n702-1\r\n702 END\r\n",
                        _ if speaking => continue,
                        "SPEAK" => {
                            speaking = true;
                            "230 OK RECEIVING DATA\r\n"
                        }
                        "LIST SYNTHESIS_VOICES" => "249-English (America)\ten-US\tnone\r\n249-Spanish\tes\tfemale1\r\n249 OK VOICE LIST SENT\r\n",
                        x if x.contains("SYNTHESIS_VOICE Nobody") => "408 ERR NO SUCH VOICE\r\n",
                        _ => "208 OK\r\n",
                    };
                    let _ = out.write_all(back.as_bytes());
                }
            }
        });
        let list = parse_voices(&say_at(&at, &["-L".into()], "").unwrap());
        assert_eq!((list[0].name.as_str(), list[0].language.as_str(), list[1].variant.as_str()), ("English (America)", "en-US", "female1"));
        let way = Way { rate: 20, voice: "Nobody".into(), language: "en".into() };
        say_at(&at, &args(&way), "In the beginning\n.\nGod").unwrap();
        say_at(&at, &["-S".into()], "").unwrap();
        let heard = heard.lock().unwrap().clone();
        for want in ["SET SELF RATE 20", "SET SELF LANGUAGE en", "In the beginning", "..", "God", "STOP ALL"] {
            assert!(heard.iter().any(|l| l == want), "{want}: {heard:?}");
        }
        // no one there: it says so, and doesn't wait
        assert!(say_at(&d.join("none"), &["-L".into()], "").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
