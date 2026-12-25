//! GNOME Shell search provider: type "John 3:16" or a phrase in the
//! Activities overview and see verses from your Bible.
//!
//! Exported on the session bus at OBJECT_PATH while the app runs; GNOME Shell
//! starts the app as a background service (see data/*.service) when needed.

use crate::config::Config;
use bible_sword::{Kind, Library, Module};
use gtk::gio;
use gtk::glib::{self, variant::ToVariant, Variant, VariantDict};
use std::cell::RefCell;
use std::sync::Arc;

pub const OBJECT_PATH: &str = "/io/github/fonzi/Bible/SearchProvider";

const XML: &str = r#"<node>
  <interface name="org.gnome.Shell.SearchProvider2">
    <method name="GetInitialResultSet"><arg type="as" name="terms" direction="in"/><arg type="as" name="results" direction="out"/></method>
    <method name="GetSubsearchResultSet"><arg type="as" name="previous_results" direction="in"/><arg type="as" name="terms" direction="in"/><arg type="as" name="results" direction="out"/></method>
    <method name="GetResultMetas"><arg type="as" name="identifiers" direction="in"/><arg type="aa{sv}" name="metas" direction="out"/></method>
    <method name="ActivateResult"><arg type="s" name="identifier" direction="in"/><arg type="as" name="terms" direction="in"/><arg type="u" name="timestamp" direction="in"/></method>
    <method name="LaunchSearch"><arg type="as" name="terms" direction="in"/><arg type="u" name="timestamp" direction="in"/></method>
  </interface>
</node>"#;

thread_local! {
    static BIBLE: RefCell<Option<Arc<Module>>> = const { RefCell::new(None) };
}

/// The reading Bible, found once per run (the shell calls on every keystroke).
pub fn bible() -> Option<Arc<Module>> {
    if let Some(m) = BIBLE.with(|b| b.borrow().clone()) {
        return Some(m);
    }
    let name = Config::load().bible;
    let lib = Library::scan();
    let m = lib
        .get(&name)
        .filter(|m| m.kind == Kind::Bible && m.is_readable())
        .or_else(|| {
            lib.of_kind(Kind::Bible)
                .into_iter()
                .find(|m| m.is_readable())
        })?;
    BIBLE.with(|b| *b.borrow_mut() = Some(m.clone()));
    Some(m)
}

/// Result ids are OSIS references, "John.3.16".
pub fn results(terms: &[String]) -> Vec<String> {
    let q = terms.join(" ");
    let q = q.trim();
    if q.len() < 3 {
        return vec![];
    }
    let mut out = vec![];
    if let Some(r) = bible_core::refs::parse(q) {
        let v = if r.verse == 0 { 1 } else { r.verse };
        out.push(format!("{}.{}.{}", r.book, r.chapter.max(1), v));
        return out;
    }
    // phrases: only when there is something worth searching for
    if q.split_whitespace().count() >= 2 || q.len() >= 5 {
        if let Some(m) = bible() {
            for (r, _) in m.search(q, 5, |_| {}) {
                out.push(format!("{}.{}.{}", r.book, r.chapter, r.verse));
            }
        }
    }
    out
}

fn meta(id: &str) -> Variant {
    let d = VariantDict::new(None);
    d.insert("id", id);
    let r = bible_core::refs::parse_osis(id);
    let name = r
        .as_ref()
        .map(|r| r.to_string())
        .unwrap_or_else(|| id.to_string());
    let text = match (&r, bible()) {
        (Some(r), Some(m)) => m
            .verse_plain(&r.book, r.chapter, r.verse)
            .unwrap_or_default(),
        _ => String::new(),
    };
    let abbr = bible().map(|m| m.abbreviation()).unwrap_or_default();
    d.insert("name", format!("{name} · {abbr}"));
    d.insert("description", text);
    d.insert("gicon", "io.github.fonzi.Bible");
    d.end()
}

/// The answer to one of the shell's calls; None for a method it doesn't have.
fn answer(method: &str, params: &Variant, open: &dyn Fn(&str), search: &dyn Fn(&str)) -> Option<Option<Variant>> {
    Some(match method {
        "GetInitialResultSet" => {
            let terms: Vec<String> = params.child_value(0).get().unwrap_or_default();
            Some((results(&terms),).to_variant())
        }
        "GetSubsearchResultSet" => {
            let terms: Vec<String> = params.child_value(1).get().unwrap_or_default();
            Some((results(&terms),).to_variant())
        }
        "GetResultMetas" => {
            let ids: Vec<String> = params.child_value(0).get().unwrap_or_default();
            let metas: Vec<Variant> = ids.iter().map(|i| meta(i)).collect();
            let arr = Variant::array_from_iter_with_type(glib::VariantTy::VARDICT, metas);
            Some(Variant::tuple_from_iter([arr]))
        }
        "ActivateResult" => {
            let id: String = params.child_value(0).get().unwrap_or_default();
            open(&id);
            None
        }
        "LaunchSearch" => {
            let terms: Vec<String> = params.child_value(0).get().unwrap_or_default();
            search(&terms.join(" "));
            None
        }
        _ => return None,
    })
}

/// Export the provider on the app's bus connection.
pub fn register(app: &adw::Application) {
    let Some(conn) = gio::prelude::ApplicationExt::dbus_connection(app) else {
        return;
    };
    register_on(&conn, app);
}

fn register_on(conn: &gio::DBusConnection, app: &adw::Application) {
    let Ok(node) = gio::DBusNodeInfo::for_xml(XML) else {
        return;
    };
    let Some(iface) = node.lookup_interface("org.gnome.Shell.SearchProvider2") else {
        return;
    };
    let (a1, a2) = (app.clone(), app.clone());
    let open = move |id: &str| {
        let file = gio::File::for_uri(&format!("bible://{id}"));
        gio::prelude::ApplicationExt::open(&a1, &[file], "");
    };
    let search = move |q: &str| {
        gio::prelude::ApplicationExt::activate(&a2);
        crate::with_ctx(|c| c.open_search(q));
    };
    let res = conn
        .register_object(OBJECT_PATH, &iface)
        .method_call(move |_, _, _, _, method, params, invocation| match answer(method, &params, &open, &search) {
            Some(v) => invocation.return_value(v.as_ref()),
            None => invocation.return_error(gio::IOErrorEnum::NotSupported, "unknown method"),
        })
        .build();
    if let Err(e) = res {
        eprintln!("search provider: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_become_ids() {
        assert_eq!(results(&["john".into(), "3:16".into()]), vec!["John.3.16"]);
        assert_eq!(results(&["Rom".into(), "8".into()]), vec!["Rom.8.1"]);
        assert!(results(&["jo".into()]).is_empty());
    }

    #[test]
    fn the_shell_s_calls_are_answered() {
        crate::testutil::ctx_with_books();
        let opened = RefCell::new(vec![]);
        let searched = RefCell::new(vec![]);
        let open = |id: &str| opened.borrow_mut().push(id.to_string());
        let search = |q: &str| searched.borrow_mut().push(q.to_string());
        let terms = vec!["John".to_string(), "3:16".to_string()];
        let first = answer("GetInitialResultSet", &(terms.clone(),).to_variant(), &open, &search).unwrap().unwrap();
        assert_eq!(first.child_value(0).get::<Vec<String>>().unwrap(), ["John.3.16"]);
        let sub = answer("GetSubsearchResultSet", &(vec!["John.3.1".to_string()], terms.clone()).to_variant(), &open, &search).unwrap().unwrap();
        assert_eq!(sub.child_value(0).get::<Vec<String>>().unwrap(), ["John.3.16"]);
        let metas = answer("GetResultMetas", &(vec!["John.3.16".to_string()],).to_variant(), &open, &search).unwrap().unwrap();
        let m = VariantDict::new(Some(&metas.child_value(0).child_value(0)));
        assert_eq!(m.lookup::<String>("id").unwrap().as_deref(), Some("John.3.16"));
        assert!(m.lookup::<String>("name").unwrap().unwrap().starts_with("John 3:16"));
        if bible().is_some() {
            assert!(m.lookup::<String>("description").unwrap().unwrap().contains("God"));
        }
        assert_eq!(answer("ActivateResult", &("John.3.16".to_string(), terms.clone(), 0u32).to_variant(), &open, &search), Some(None));
        assert_eq!(*opened.borrow(), ["John.3.16"]);
        assert_eq!(answer("LaunchSearch", &(vec!["living".to_string(), "water".to_string()], 0u32).to_variant(), &open, &search), Some(None));
        assert_eq!(*searched.borrow(), ["living water"]);
        assert_eq!(answer("Nope", &().to_variant(), &open, &search), None);
        // a phrase is searched in the Bible
        if bible().is_some() {
            assert!(!results(&["only".into(), "begotten".into()]).is_empty());
        }
        // the XML the provider is exported with is valid
        assert!(gio::DBusNodeInfo::for_xml(XML).unwrap().lookup_interface("org.gnome.Shell.SearchProvider2").is_some());
    }

    #[test]
    fn the_shell_finds_verses_over_the_bus() {
        crate::testutil::gtk_test(|| {
            crate::testutil::ctx_with_books();
            let Some((_bus, ours, shell)) = crate::testutil::private_bus() else { return };
            let app = adw::Application::builder().application_id("org.test.provider").build();
            register_on(&ours, &app);
            let name = ours.unique_name().unwrap();
            let call = |method: &str, args: Variant| {
                let shell = shell.clone();
                let (name, method) = (name.to_string(), method.to_string());
                let res = std::rc::Rc::new(RefCell::new(None));
                let r = res.clone();
                shell.call(Some(&name), OBJECT_PATH, "org.gnome.Shell.SearchProvider2", &method, Some(&args), None, gio::DBusCallFlags::NONE, 2000, gio::Cancellable::NONE, move |v| *r.borrow_mut() = Some(v));
                for _ in 0..400 {
                    if res.borrow().is_some() {
                        break;
                    }
                    crate::testutil::pump();
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let out = res.borrow_mut().take().expect("an answer");
                out
            };
            let found = call("GetInitialResultSet", (vec!["John 3:16".to_string()],).to_variant()).unwrap();
            assert_eq!(found.child_value(0).get::<Vec<String>>().unwrap(), ["John.3.16"]);
            let metas = call("GetResultMetas", (vec!["John.3.16".to_string()],).to_variant()).unwrap();
            assert_eq!(metas.child_value(0).n_children(), 1);
            assert!(call("Unknown", ().to_variant()).is_err(), "an unknown method is an error");
        });
    }
}
