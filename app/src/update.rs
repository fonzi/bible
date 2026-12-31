//! Updates: once a day (if allowed in Preferences) ask GitHub for the latest
//! release. When a newer version exists, a banner offers to update: the new
//! .deb is downloaded and installed with the system's own password prompt,
//! then the app offers to restart.

use crate::ctx::Ctx;
use adw::prelude::*;
use gtk::{gio, glib};
use std::rc::Rc;

const LATEST: &str = "https://api.github.com/repos/fonzi/bible/releases/latest";
const PAGE: &str = "https://github.com/fonzi/bible/releases";
const RELEASES: &str = "https://github.com/fonzi/bible/releases/download/";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    /// the package to install: its address, and what it must hash to
    pub deb: Option<(String, String)>,
    pub page: String,
}

/// "0.6.10" → (0, 6, 10); anything unparsable counts as 0.
fn parts(v: &str) -> (u32, u32, u32) {
    let mut it = v.trim_start_matches('v').split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    parts(candidate) > parts(current)
}

/// Ask GitHub for the latest release (blocking; run off the main thread).
pub fn fetch_latest() -> Result<Release, String> {
    // for testing the banner: BIBLE_APP_FAKE_UPDATE=0.9.0
    if let Ok(v) = std::env::var("BIBLE_APP_FAKE_UPDATE") {
        return Ok(Release { version: v, deb: None, page: "https://github.com/fonzi/bible/releases".into() });
    }
    let bytes = bible_sword::install::get_bytes(LATEST)
        .map_err(|e| e.to_string())?
        .ok_or("no releases yet")?;
    parse_release(&bytes)
}

/// Read GitHub's answer for the latest release: its version, the .deb to
/// install if there is one, and its page.
fn parse_release(bytes: &[u8]) -> Result<Release, String> {
    let j: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let tag = j["tag_name"].as_str().ok_or("no version in the release")?;
    // only this project's own releases, and only with GitHub's checksum: it
    // is installed with the administrator's rights
    let deb = j["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("_amd64.deb")))
        .and_then(|a| Some((a["browser_download_url"].as_str()?, a["digest"].as_str()?.strip_prefix("sha256:")?)))
        .filter(|(url, sum)| url.starts_with(RELEASES) && !url.contains("..") && sum.len() == 64)
        .map(|(url, sum)| (url.to_string(), sum.to_lowercase()));
    Ok(Release {
        version: tag.trim_start_matches('v').to_string(),
        deb,
        page: j["html_url"].as_str().filter(|p| p.starts_with(PAGE)).unwrap_or(PAGE).to_string(),
    })
}

/// A file's SHA-256, in hex.
fn sha256(file: &std::path::Path) -> std::io::Result<String> {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    let (mut f, mut part) = (std::fs::File::open(file)?, vec![0u8; 64 << 10]);
    loop {
        match std::io::Read::read(&mut f, &mut part)? {
            0 => break,
            n => h.update(&part[..n]),
        }
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Whether what was downloaded is what was released.
fn check_package(file: &std::path::Path, sum: &str) -> Result<(), String> {
    match sha256(file) {
        Ok(got) if got == sum => Ok(()),
        Ok(_) => Err("the download isn't the file that was released, so it wasn't installed".into()),
        Err(e) => Err(format!("the download can't be read: {e}")),
    }
}

/// Download the package, check it, and install it with the system password
/// prompt.
fn install(url: &str, sum: &str) -> Result<(), String> {
    let dir = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("bible-app/update");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(url.rsplit('/').next().unwrap_or("bible-app.deb"));
    bible_sword::install::download_file(url, &file, &mut |_, _| {}).map_err(|e| format!("download failed: {e}"))?;
    if let Err(e) = check_package(&file, sum) {
        let _ = std::fs::remove_file(&file);
        return Err(e);
    }
    let status = std::process::Command::new("pkexec")
        .args(["apt-get", "install", "-y", "--allow-downgrades"])
        .arg(&file)
        .status()
        .map_err(|e| format!("couldn't start the installer: {e}"))?;
    let _ = std::fs::remove_file(&file);
    match status.code() {
        Some(0) => Ok(()),
        Some(126) | Some(127) => Err("the password prompt was cancelled".into()),
        _ => Err("the installer reported a problem".into()),
    }
}

/// Check now if allowed and due (once a day), or always when `force`.
/// `report` gets a line for Preferences ("You have the latest version", …).
pub fn check(ctx: &Rc<Ctx>, banner: &adw::Banner, force: bool, report: Option<Box<dyn Fn(String)>>) {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    {
        let cfg = ctx.config.borrow();
        if cfg.offline || (!force && (!cfg.check_updates || cfg.update_checked == today)) {
            if let (true, Some(f)) = (cfg.offline, &report) {
                f("Work offline is on".into());
            }
            return;
        }
    }
    ctx.config.borrow_mut().update_checked = today;
    ctx.save_config();
    let banner = banner.clone();
    let ctx = ctx.clone();
    glib::spawn_future_local(async move {
        let res = gio::spawn_blocking(fetch_latest).await.unwrap_or(Err("check failed".into()));
        match res {
            Ok(r) if is_newer(&r.version, CURRENT) => {
                if let Some(f) = &report {
                    f(crate::i18n::t("Version {} is available").replace("{}", &r.version.to_string()));
                }
                offer(&ctx, &banner, r);
            }
            Ok(_) => {
                if let Some(f) = &report {
                    f(crate::i18n::t("You have the latest version ({})").replace("{}", CURRENT));
                }
            }
            Err(e) => {
                crate::log::info(&format!("update check: {e}"));
                if let Some(f) = &report {
                    f(crate::i18n::t("Couldn’t check. Are you online?"));
                }
            }
        }
    });
}

fn offer(ctx: &Rc<Ctx>, banner: &adw::Banner, r: Release) {
    // Flatpaks are updated by GNOME Software or `flatpak update`
    if std::path::Path::new("/.flatpak-info").exists() {
        return;
    }
    let can_install = r.deb.is_some() && glib::find_program_in_path("pkexec").is_some();
    show_offer(ctx, banner, r, can_install);
}

/// The banner offering a newer version: Update (installs the .deb) when it
/// can, else Download (opens the release page).
fn show_offer(ctx: &Rc<Ctx>, banner: &adw::Banner, r: Release, can_install: bool) {
    banner.set_title(&crate::i18n::t("Bible {} is available. You have {}.").replacen("{}", &r.version, 1).replacen("{}", CURRENT, 1));
    banner.set_button_label(Some(&crate::i18n::t(if can_install { "Update" } else { "Download" })));
    banner.set_revealed(true);
    // 0: offering, 1: updating, 2: updated and ready to restart
    let state = Rc::new(std::cell::Cell::new(0u8));
    let web = ctx.clone();
    banner.connect_button_clicked(move |b| match state.get() {
        2 => restart(),
        1 => {}
        _ if !can_install => {
            web.open_web(&r.page);
            b.set_revealed(false);
        }
        _ => {
            state.set(1);
            b.set_title(&crate::i18n::t("Updating to {}…").replace("{}", &r.version.to_string()));
            b.set_button_label(None);
            let (url, sum) = r.deb.clone().unwrap_or_default();
            let (b, version, state) = (b.clone(), r.version.clone(), state.clone());
            glib::spawn_future_local(async move {
                let res = gio::spawn_blocking(move || crate::jobs::run("update", &crate::i18n::t("A new version of Bible"), "folder-download-symbolic", None, || install(&url, &sum)))
                    .await
                    .unwrap_or(Err("update failed".into()));
                match res {
                    Ok(()) => {
                        state.set(2);
                        b.set_title(&crate::i18n::t("Updated to {}. Restart to use it.").replacen("{}", &version, 1));
                        b.set_button_label(Some(&crate::i18n::t("Restart")));
                    }
                    Err(e) => {
                        crate::log::error(&format!("update: {e}"));
                        state.set(0);
                        b.set_title(&format!("Couldn’t update: {e}."));
                        b.set_button_label(Some(&crate::i18n::t("Try again")));
                    }
                }
            });
        }
    });
}

/// Start the newly installed app and close this one.
fn restart() {
    if let Ok(exe) = std::env::current_exe() {
        let exe = std::path::PathBuf::from(exe.to_string_lossy().trim_end_matches(" (deleted)"));
        let _ = std::process::Command::new(exe).spawn();
    }
    if let Some(app) = gio::Application::default() {
        app.quit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_is_read_from_githubs_answer() {
        let json = br#"{
            "tag_name": "v0.16.0",
            "html_url": "https://github.com/fonzi/bible/releases/tag/v0.16.0",
            "assets": [
                {"name": "bible-app-0.16.0.flatpak", "browser_download_url": "https://x/flatpak"},
                {"name": "bible-app_0.16.0-1_amd64.deb", "digest": "sha256:91CFD5A212CBBC48B2124F5DC18A0F8F13FE9B6B9AB52242003387EE9F0CCBFA", "browser_download_url": "https://github.com/fonzi/bible/releases/download/v0.16.0/bible-app_0.16.0-1_amd64.deb"},
                {"name": "bible-app-0.16.0-windows_untested.zip", "browser_download_url": "https://x/zip"}
            ]
        }"#;
        let r = parse_release(json).unwrap();
        assert_eq!(r.version, "0.16.0", "without the v");
        let (url, sum) = r.deb.expect("the .deb, not the other files");
        assert!(url.ends_with("_amd64.deb"));
        assert_eq!(sum, "91cfd5a212cbbc48b2124f5dc18a0f8f13fe9b6b9ab52242003387ee9f0ccbfa");
        assert_eq!(r.page, "https://github.com/fonzi/bible/releases/tag/v0.16.0");
    }

    #[test]
    fn only_this_project_s_package_with_its_checksum_is_installed() {
        let sum = "a".repeat(64);
        let offered = |url: &str, digest: &str| parse_release(format!(r#"{{"tag_name":"v9.9.9","html_url":"https://evil.example/x","assets":[{{"name":"x_amd64.deb","browser_download_url":"{url}","digest":"{digest}"}}]}}"#).as_bytes()).unwrap();
        let ours = format!("{RELEASES}v9.9.9/x_amd64.deb");
        assert!(offered(&ours, &format!("sha256:{sum}")).deb.is_some());
        for (url, d) in [
            ("http://github.com/fonzi/bible/releases/download/v9/x_amd64.deb".to_string(), format!("sha256:{sum}")),
            ("https://github.com/someone/else/releases/download/v9/x_amd64.deb".into(), format!("sha256:{sum}")),
            (format!("{RELEASES}../../../else/x_amd64.deb"), format!("sha256:{sum}")),
            (ours.clone(), String::new()),
            (ours, "sha256:0000".into()),
        ] {
            let r = offered(&url, &d);
            assert_eq!(r.deb, None, "{url} {d}");
            assert_eq!(r.page, PAGE, "nor is another site opened");
        }
        // what was downloaded has to be it
        let f = std::env::temp_dir().join(format!("bible-sum-{}", std::process::id()));
        std::fs::write(&f, "abc").unwrap();
        assert!(check_package(&f, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
        assert!(check_package(&f, &sum).unwrap_err().contains("wasn't installed"));
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn a_release_without_a_deb_or_page_still_reads() {
        let r = parse_release(br#"{"tag_name": "0.17.0", "assets": []}"#).unwrap();
        assert_eq!(r.version, "0.17.0");
        assert_eq!(r.deb, None);
        assert_eq!(r.page, "https://github.com/fonzi/bible/releases", "the releases page instead");
        let r = parse_release(br#"{"tag_name": "0.17.0"}"#).unwrap();
        assert_eq!(r.deb, None, "no assets at all");
    }

    #[test]
    fn a_broken_answer_is_an_error_not_a_crash() {
        assert!(parse_release(b"not json").is_err());
        assert_eq!(parse_release(br#"{"message": "Not Found"}"#).unwrap_err(), "no version in the release");
    }

    fn ctx_with(f: impl FnOnce(&mut crate::config::Config)) -> Rc<Ctx> {
        let ctx = crate::testutil::ctx();
        f(&mut ctx.config.borrow_mut());
        ctx
    }

    #[test]
    fn offline_no_check_is_made_and_preferences_hear_why() {
        crate::testutil::gtk_test(|| {
            let ctx = ctx_with(|c| {
                c.offline = true;
                c.update_checked = String::new();
            });
            let said = Rc::new(std::cell::RefCell::new(vec![]));
            let s = said.clone();
            check(&ctx, &adw::Banner::new(""), true, Some(Box::new(move |m| s.borrow_mut().push(m))));
            assert_eq!(*said.borrow(), ["Work offline is on"]);
            assert_eq!(ctx.config.borrow().update_checked, "", "nothing was checked");
        });
    }

    #[test]
    fn the_daily_check_waits_for_tomorrow_and_can_be_turned_off() {
        crate::testutil::gtk_test(|| {
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            // already checked today: nothing happens, nothing is said
            let ctx = ctx_with(|c| {
                c.offline = false;
                c.check_updates = true;
                c.update_checked = today.clone();
            });
            let said = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
            let s = said.clone();
            check(&ctx, &adw::Banner::new(""), false, Some(Box::new(move |m| s.borrow_mut().push(m))));
            assert!(said.borrow().is_empty());
            // turned off in Preferences: no check, the day isn't recorded
            let ctx = ctx_with(|c| {
                c.offline = false;
                c.check_updates = false;
                c.update_checked = "2000-01-01".into();
            });
            check(&ctx, &adw::Banner::new(""), false, None);
            assert_eq!(ctx.config.borrow().update_checked, "2000-01-01");
        });
    }

    fn release(deb: Option<&str>) -> Release {
        Release { version: "9.9.9".into(), deb: deb.map(|d| (d.to_string(), String::new())), page: "https://example.org/r".into() }
    }

    #[test]
    fn the_banner_offers_an_update_it_can_install() {
        crate::testutil::gtk_test(|| {
            let b = adw::Banner::new("");
            show_offer(&crate::testutil::ctx(), &b, release(Some("https://x/deb")), true);
            assert!(b.is_revealed());
            assert_eq!(b.title(), format!("Bible 9.9.9 is available. You have {CURRENT}."));
            assert_eq!(b.button_label().as_deref(), Some("Update"));
        });
    }

    #[test]
    fn without_a_package_to_install_the_banner_offers_the_download_page() {
        crate::testutil::gtk_test(|| {
            let b = adw::Banner::new("");
            show_offer(&crate::testutil::ctx(), &b, release(None), false);
            assert_eq!(b.button_label().as_deref(), Some("Download"));
            assert!(b.is_revealed());
        });
    }

    /// the fake release is read from the environment, one test at a time
    static FAKE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn check_with_fake(version: &str) -> (Vec<String>, adw::Banner) {
        let _one = FAKE.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("BIBLE_APP_FAKE_UPDATE", version);
        let ctx = ctx_with(|c| c.offline = false);
        let said = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let s = said.clone();
        let banner = adw::Banner::new("");
        check(&ctx, &banner, true, Some(Box::new(move |m| s.borrow_mut().push(m))));
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        assert_eq!(ctx.config.borrow().update_checked, today, "the day is recorded");
        for _ in 0..200 {
            if !said.borrow().is_empty() {
                break;
            }
            crate::testutil::pump();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        std::env::remove_var("BIBLE_APP_FAKE_UPDATE");
        let out = said.borrow().clone();
        (out, banner)
    }

    #[test]
    fn a_newer_release_is_offered_and_the_latest_is_said_so() {
        crate::testutil::gtk_test(|| {
            let (said, banner) = check_with_fake("99.0.0");
            assert_eq!(said, ["Version 99.0.0 is available"]);
            if !std::path::Path::new("/.flatpak-info").exists() {
                assert!(banner.is_revealed());
                assert_eq!(banner.button_label().as_deref(), Some("Download"), "no package to install");
            }
            let (said, banner) = check_with_fake("0.0.1");
            assert_eq!(said, [format!("You have the latest version ({CURRENT})")]);
            assert!(!banner.is_revealed());
        });
    }

    #[test]
    fn an_update_that_fails_says_so_and_can_be_tried_again() {
        crate::testutil::gtk_test(|| {
            let b = adw::Banner::new("");
            show_offer(&crate::testutil::ctx(), &b, release(Some("http://127.0.0.1:9/bible-app_9.9.9_amd64.deb")), true);
            b.emit_by_name::<()>("button-clicked", &[]);
            assert_eq!(b.title(), "Updating to 9.9.9…");
            assert!(b.button_label().is_none_or(|l| l.is_empty()), "nothing to press while it updates");
            b.emit_by_name::<()>("button-clicked", &[]);
            for _ in 0..300 {
                if b.title().starts_with("Couldn’t") {
                    break;
                }
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(b.title().starts_with("Couldn’t update: download failed"), "{}", b.title());
            assert_eq!(b.button_label().as_deref(), Some("Try again"));
            // the offer, from what was found: no package, so the page
            let ctx = crate::testutil::ctx();
            let b = adw::Banner::new("");
            offer(&ctx, &b, release(None));
            if !std::path::Path::new("/.flatpak-info").exists() {
                assert_eq!(b.button_label().as_deref(), Some("Download"));
            }
        });
    }

    #[test]
    fn a_package_that_wont_download_is_an_error() {
        let e = install("http://127.0.0.1:9/bible-app_9.9.9_amd64.deb", "").unwrap_err();
        assert!(e.starts_with("download failed"), "{e}");
    }

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("0.6.2", "0.6.1"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.6.1", "0.6.1"));
        assert!(!is_newer("0.5.9", "0.6.0"));
        assert!(!is_newer("garbage", "0.1.0"));
        assert!(is_newer("0.16.0-rc1", "0.15.9"), "a suffix after the numbers is ignored");
        assert!(!is_newer("0.16", "0.16.0"), "a missing part counts as 0");
    }
}
