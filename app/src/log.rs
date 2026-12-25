//! A small log file, so problems can be reported: panics with backtraces,
//! GTK/GStreamer warnings (without the words they quote), and the app's own notes (downloads, playback).
//! Kept at ~/.local/state/bible-app/bible-app.log and trimmed at startup.

use std::io::Write;
use std::path::PathBuf;

pub fn dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .unwrap_or_else(std::env::temp_dir)
        .join("bible-app")
}

pub fn path() -> PathBuf {
    dir().join("bible-app.log")
}

/// Append a line with a timestamp; also echoed to stderr.
pub fn write(level: &str, msg: &str) {
    let line = format!("{} {level:<7} {msg}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    eprint!("{line}");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path()) {
        let _ = f.write_all(line.as_bytes());
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| only_mine(&path()));
    }
}

/// Other accounts on the computer can't read this file.
pub fn only_mine(p: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = p; // in the user's own folder there, which is closed to others
}

pub fn info(msg: &str) {
    write("INFO", msg);
}

pub fn error(msg: &str) {
    write("ERROR", msg);
}

/// Past 400 KB, keep the last ~200 KB, from the start of a line.
fn trim(path: &std::path::Path) {
    if let Ok(text) = std::fs::read_to_string(path) {
        if text.len() > 400_000 {
            let mut cut = text.len() - 200_000;
            while !text.is_char_boundary(cut) {
                cut += 1;
            }
            let start = text[cut..].find('\n').map(|i| cut + i + 1).unwrap_or(cut);
            let _ = std::fs::write(path, &text[start..]);
        }
    }
}

/// Start logging: trim the old log, catch panics and GLib warnings.
pub fn init() {
    let _ = std::fs::create_dir_all(dir());
    trim(&path());
    info(&format!("Bible {} starting", env!("CARGO_PKG_VERSION")));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let bt = std::backtrace::Backtrace::force_capture();
        write("PANIC", &format!("{p}\n{bt}"));
        default(p);
    }));
    // GTK's own messages come through GLib's writer (once per process)
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        gtk::glib::log_set_writer_func(|level, fields| {
            use gtk::glib::LogLevel;
            let lv = match level {
                LogLevel::Error => "ERROR",
                LogLevel::Critical => "CRIT",
                LogLevel::Warning => "WARN",
                LogLevel::Message => "MSG",
                _ => return gtk::glib::log_writer_default(level, fields),
            };
            let get = |k: &str| fields.iter().find(|f| f.key() == k).and_then(|f| f.value_str()).unwrap_or("");
            write(lv, &format!("[{}] {}", get("GLIB_DOMAIN"), without_words(get("MESSAGE"))));
            gtk::glib::LogWriterOutput::Handled
        });
    });
}

/// GTK quotes what it was showing in some messages ("Failed to set text
/// '…'"), which can be the person's own words: only its own names stay.
fn without_words(msg: &str) -> String {
    if let Some(i) = msg.find(" from markup due to error") {
        return format!("Failed to set text …{}", &msg[i..].split(':').next().unwrap_or(""));
    }
    let mut out = String::new();
    let mut rest = msg;
    while let Some(i) = rest.find(['\'', '"', '“']) {
        let open = rest[i..].chars().next().unwrap();
        let close = if open == '“' { '”' } else { open };
        let from = i + open.len_utf8();
        // an apostrophe ("can't") opens nothing
        let inside_word = rest[..i].ends_with(char::is_alphanumeric);
        match rest[from..].find(close).filter(|_| !inside_word) {
            Some(n) => {
                let said = &rest[from..from + n];
                let name = said.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')) && ["Gtk", "Gdk", "Gsk", "Adw", "Pango", "G", "gtk", "gdk", "g_"].iter().any(|p| said.starts_with(p));
                out.push_str(&rest[..from]);
                out.push_str(if name { said } else { "…" });
                out.push(close);
                rest = &rest[from + n + close.len_utf8()..];
            }
            None => {
                out.push_str(&rest[..from]);
                rest = &rest[from..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_appended_with_a_time_and_a_level() {
        crate::testutil::isolate();
        let _ = std::fs::create_dir_all(dir());
        let tag = format!("log-test-{}", std::process::id());
        info(&format!("{tag} first"));
        error(&format!("{tag} second"));
        let text = std::fs::read_to_string(path()).unwrap();
        let mine: Vec<&str> = text.lines().filter(|l| l.contains(&tag)).collect();
        assert_eq!(mine.len(), 2);
        assert!(mine[0].ends_with(&format!("INFO    {tag} first")), "{}", mine[0]);
        assert!(mine[1].contains(&format!("ERROR   {tag} second")));
        // "2026-12-06 18:51:00 " first
        let stamp = &mine[0][..19];
        assert!(chrono::NaiveDateTime::parse_from_str(stamp, "%Y-%m-%d %H:%M:%S").is_ok(), "{stamp}");
        assert!(dir().ends_with("bible-app"));
    }

    #[test]
    fn init_notes_the_start_and_catches_glib_warnings() {
        crate::testutil::isolate();
        init();
        let tag = format!("log-init-{}", std::process::id());
        gtk::glib::g_warning!("bible-test", "{tag} a warning");
        gtk::glib::g_critical!("bible-test", "{tag} a critical");
        gtk::glib::g_debug!("bible-test", "{tag} a debug line");
        let text = std::fs::read_to_string(path()).unwrap();
        assert!(text.contains(&format!("Bible {} starting", env!("CARGO_PKG_VERSION"))));
        assert!(text.contains(&format!("WARN    [bible-test] {tag} a warning")));
        assert!(text.contains(&format!("CRIT    [bible-test] {tag} a critical")));
        assert!(!text.contains(&format!("{tag} a debug line")), "debug lines aren't kept");
        // the way GTK writes its own
        gtk::glib::log_structured!("Gtk", gtk::glib::LogLevel::Warning, { "MESSAGE" => format!("{tag} from GTK"); });
        assert!(std::fs::read_to_string(path()).unwrap().contains(&format!("WARN    [Gtk] {tag} from GTK")));
    }

    #[cfg(unix)]
    #[test]
    fn a_private_file_is_only_its_owners() {
        use std::os::unix::fs::PermissionsExt;
        let p = std::env::temp_dir().join(format!("bible-mine-{}", std::process::id()));
        std::fs::write(&p, "x").unwrap();
        only_mine(&p);
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn gtk_s_messages_are_kept_without_the_person_s_words() {
        assert_eq!(without_words("Failed to set text 'Mum & Dad's note' from markup due to error parsing markup: near 'Mum'"), "Failed to set text … from markup due to error parsing markup");
        assert_eq!(without_words("Finalizing GtkSearchEntry 'GtkText', can't find \"my prayer\""), "Finalizing GtkSearchEntry 'GtkText', can't find \"…\"");
        assert_eq!(without_words("plain"), "plain");
    }

    fn temp(name: &str) -> std::path::PathBuf {
        crate::testutil::isolate();
        let d = std::env::temp_dir().join(format!("bible-log-{}-{name}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d.join("bible-app.log")
    }

    #[test]
    fn a_long_log_keeps_its_last_200_kb_from_a_line_start() {
        let p = temp("long");
        let text: String = (0..12_000).map(|i| format!("line {i:05} {}\n", "x".repeat(30))).collect();
        assert!(text.len() > 400_000);
        std::fs::write(&p, &text).unwrap();
        trim(&p);
        let kept = std::fs::read_to_string(&p).unwrap();
        assert!(kept.len() <= 200_000 && kept.len() > 190_000, "{}", kept.len());
        assert!(kept.starts_with("line "), "starts at a whole line");
        assert!(kept.ends_with(&format!("line 11999 {}\n", "x".repeat(30))), "the newest line kept");
    }

    #[test]
    fn a_short_log_is_left_alone() {
        let p = temp("short");
        std::fs::write(&p, "one\ntwo\n").unwrap();
        trim(&p);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "one\ntwo\n");
        trim(&p.with_file_name("missing.log")); // no file: nothing happens
    }

    #[test]
    fn trimming_never_splits_a_character() {
        let p = temp("utf8");
        // many-byte characters everywhere, so the cut point lands inside one
        let text: String = (0..60_000).map(|_| "ἀγάπη\n").collect();
        std::fs::write(&p, &text).unwrap();
        trim(&p);
        let kept = std::fs::read_to_string(&p).expect("still valid UTF-8");
        assert!(kept.starts_with("ἀγάπη\n"));
    }
}
