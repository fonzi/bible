//! Who wrote what's in the church fathers' volumes: when he lived, what he
//! was, when a work was written where that's known, and Wikipedia's article
//! on him, kept for offline reading.
//!
//! Years and offices are those of Wikipedia's "Church Fathers" and "List of
//! Church Fathers"; the dates of Augustine's works, of its "Bibliography of
//! Augustine of Hippo" (read December 2026). Where neither gives a date, none
//! is given here.

use crate::article::{label, Want, TALL};
use crate::ctx::Ctx;
use crate::fathers_data::title_of;
use crate::i18n::t;
use adw::prelude::*;
use std::rc::Rc;
use std::sync::Arc;

pub struct Author {
    /// as the volumes' titles name him
    pub name: &'static str,
    pub years: &'static str,
    pub was: &'static str,
    /// Wikipedia's article
    pub article: &'static str,
}

const fn a(name: &'static str, years: &'static str, was: &'static str, article: &'static str) -> Author {
    Author { name, years, was, article }
}

pub const AUTHORS: &[Author] = &[
    a("Justin Martyr", "died 165", "", "Justin Martyr"),
    a("Irenaeus", "c. 130 – c. 202", "bishop of Lyon in Gaul", "Irenaeus"),
    a("Hermas", "", "author of The Shepherd", "The Shepherd of Hermas"),
    a("Tatian", "died 185", "", "Tatian"),
    a("Athenagoras", "died 190", "", "Athenagoras of Athens"),
    a("Theophilus", "died between 183 and 185", "of Antioch", "Theophilus of Antioch"),
    a("Clement of Alexandria", "c. 150 – 215", "teacher of the church of Alexandria", "Clement of Alexandria"),
    a("Tertullian", "c. 155 – c. 222", "the first of the Latin fathers", "Tertullian"),
    a("Minucius Felix", "died 250", "", "Marcus Minucius Felix"),
    a("Commodian", "3rd century", "", "Commodian"),
    a("Origen", "c. 185 – c. 254", "scholar and theologian of Alexandria", "Origen"),
    a("Hippolytus", "died 235", "of Rome", "Hippolytus of Rome"),
    a("Cyprian", "c. 200 – 258", "bishop of Carthage", "Cyprian"),
    a("Caius", "3rd century", "", "Caius (presbyter)"),
    a("Novatian", "died 258", "", "Novatian"),
    a("Gregory Thaumaturgus", "died 270", "", "Gregory Thaumaturgus"),
    a("Dionysius", "died 264", "bishop of Alexandria", "Pope Dionysius of Alexandria"),
    a("Julius Africanus", "died 240", "", "Sextus Julius Africanus"),
    a("Methodius", "died 311", "of Olympus", "Methodius of Olympus"),
    a("Arnobius", "died 330", "of Sicca", "Arnobius"),
    a("Lactantius", "died 325", "", "Lactantius"),
    a("Victorinus", "died 303", "of Pettau", "Victorinus of Pettau"),
    a("Augustine", "354–430", "bishop of Hippo in North Africa", "Augustine of Hippo"),
    a("Chrysostom", "c. 347 – 407", "preacher at Antioch, then archbishop of Constantinople", "John Chrysostom"),
    a("Eusebius", "died 339", "of Caesarea", "Eusebius"),
    a("Socrates", "died 439", "of Constantinople", "Socrates of Constantinople"),
    a("Sozomen", "died 450", "", "Sozomen"),
    a("Theodoret", "died 458", "of Cyrus", "Theodoret"),
    a("Jerome", "c. 347 – 420", "translator of the Bible into Latin", "Jerome"),
    a("Gennadius", "died 496", "of Massilia", "Gennadius of Massilia"),
    a("Rufinus", "died 410", "", "Tyrannius Rufinus"),
    a("Athanasius", "c. 296 – 373", "bishop of Alexandria", "Athanasius of Alexandria"),
    a("Gregory of Nyssa", "c. 332 – 395", "bishop of Nyssa", "Gregory of Nyssa"),
    a("Cyril of Jerusalem", "died 386", "", "Cyril of Jerusalem"),
    a("Gregory Nazianzen", "329 – c. 390", "archbishop of Constantinople", "Gregory of Nazianzus"),
    a("Basil", "c. 330 – 379", "bishop of Caesarea", "Basil of Caesarea"),
    a("Hilary of Poitiers", "c. 300 – c. 368", "bishop of Poitiers", "Hilary of Poitiers"),
    a("John of Damascus", "c. 676 – 749", "monk, priest and hymn writer", "John of Damascus"),
    a("Ambrose", "340–397", "archbishop of Milan", "Ambrose"),
    a("Sulpitius Severus", "died 425", "disciple and biographer of Martin of Tours", "Sulpicius Severus"),
    a("Vincent of Lérins", "died 450", "", "Vincent of Lérins"),
    a("John Cassian", "died 435", "", "John Cassian"),
    a("Leo the Great", "c. 400 – 461", "bishop of Rome", "Pope Leo I"),
    a("Gregory the Great", "c. 540 – 604", "bishop of Rome", "Pope Gregory I"),
    a("Ephraim Syrus", "c. 306 – 373", "Syriac deacon and hymn writer", "Ephrem the Syrian"),
    a("Aphrahat", "c. 270 – c. 345", "Syriac author and ascetic", "Aphrahat"),
];

/// When a work was written: the volume, words that are all in the work's
/// title there (small letters), and when.
const WRITTEN: &[(&str, &[&str], &str)] = &[
    ("npnf101", &["confession"], "397–400"),
    ("npnf102", &["city of god"], "412–426"),
    ("npnf102", &["christian doctrine"], "396–427"),
    ("npnf103", &["trinity"], "399 to 419 or 426"),
    ("npnf103", &["enchiridion"], "421"),
    ("npnf103", &["catechising"], "399"),
    ("npnf103", &["faith and the creed"], "393"),
    ("npnf103", &["profit of believing"], "391–392"),
    ("npnf103", &["lying"], "395"),
    ("npnf103", &["work of monks"], "400"),
    ("npnf103", &["patience"], "415–417"),
    ("npnf103", &["care to be had for the dead"], "422"),
    ("npnf103", &["virginity"], "401"),
    ("npnf103", &["widowhood"], "414"),
    ("npnf104", &["faustus"], "400"),
    ("npnf104", &["baptism", "donatists"], "404"),
    ("npnf104", &["petilian"], "401–405"),
    ("npnf104", &["fortunatus"], "392"),
    ("npnf104", &["two souls"], "391–392"),
    ("npnf104", &["nature of good"], "399"),
    ("npnf105", &["merits"], "412"),
    ("npnf105", &["spirit and the letter"], "412"),
    ("npnf105", &["nature and grace"], "413–417"),
    ("npnf105", &["original sin"], "418"),
    ("npnf105", &["marriage and concupiscence"], "419–420"),
    ("npnf105", &["two letters of the pelagians"], "420"),
    ("npnf105", &["grace and free will"], "424–427"),
    ("npnf105", &["rebuke and grace"], "426 or 427"),
    ("npnf105", &["predestination"], "428 or 429"),
    ("npnf105", &["perseverance"], "428 or 429"),
    ("npnf106", &["sermon on the mount"], "394"),
    ("npnf106", &["harmony"], "400"),
    ("npnf107", &["first epistle"], "407"),
    ("npnf107", &["gospel", "john"], "406–420"),
    ("npnf107", &["soliloq"], "386 or 387"),
    ("npnf108", &["psalm"], "392–422"),
    ("npnf109", &["statues"], "in Lent, 387"),
    ("npnf110", &["matthew"], "between 386 and 393"),
];

/// The writers in a volume, by its title.
pub fn of_volume(id: &str) -> Vec<&'static Author> {
    let title = title_of(id);
    let mut all: Vec<(usize, &Author)> = AUTHORS.iter().filter_map(|x| title.find(x.name).map(|i| (i, x))).collect();
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

/// Who wrote a work in a volume: the volume's one writer, or the one its
/// title names. None when it can't be told.
pub fn of_work(id: &str, work: &str) -> Option<&'static Author> {
    let all = of_volume(id);
    match all.as_slice() {
        [one] => Some(one),
        _ => {
            let mut named = all.into_iter().filter(|x| work.contains(x.name));
            named.next().filter(|_| named.next().is_none())
        }
    }
}

/// When a work was written, where that's known.
pub fn written(id: &str, work: &str) -> Option<&'static str> {
    let w = work.to_lowercase();
    WRITTEN.iter().find(|(v, keys, _)| *v == id && keys.iter().all(|k| w.contains(k))).map(|x| x.2)
}

/// "354–430 · bishop of Hippo in North Africa"
pub fn line(x: &Author) -> String {
    [x.years, x.was].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

/// The 1911 Britannica's articles on them, each looked up on Wikisource. Those
/// it has none on, or that couldn't be told from another of the name, aren't
/// here.
const BRITANNICA: &[(&str, &str)] = &[
    ("Justin Martyr", "Justin Martyr"),
    ("Irenaeus", "Irenaeus"),
    ("Hermas", "Hermas, Shepherd of"),
    ("Tatian", "Tatian"),
    ("Athenagoras", "Athenagoras"),
    ("Clement of Alexandria", "Clement of Alexandria"),
    ("Tertullian", "Tertullian"),
    ("Minucius Felix", "Minucius, Felix Marcus"),
    ("Commodian", "Commodianus"),
    ("Origen", "Origen"),
    ("Hippolytus", "Hippolytus (writer)"),
    ("Cyprian", "Cyprian, Saint"),
    ("Novatian", "Novatianus"),
    ("Julius Africanus", "Africanus, Sextus Julius"),
    ("Arnobius", "Arnobius (writer)"),
    ("Lactantius", "Lactantius Firmianus"),
    ("Augustine", "Augustine, Saint (of Hippo)"),
    ("Chrysostom", "Chrysostom"),
    ("Eusebius", "Eusebius of Caesarea"),
    ("Socrates", "Socrates (historian)"),
    ("Sozomen", "Sozomen"),
    ("Theodoret", "Theodoret"),
    ("Jerome", "Jerome, St"),
    ("Rufinus", "Rufinus, Tyrannius"),
    ("Athanasius", "Athanasius"),
    ("Gregory of Nyssa", "Gregory, St, of Nyssa"),
    ("Cyril of Jerusalem", "Cyril (bishop of Jerusalem)"),
    ("Gregory Nazianzen", "Gregory, St, of Nazianzus"),
    ("Basil", "Basil (Caesarea)"),
    ("Hilary of Poitiers", "Hilarius, St (Poitiers)"),
    ("John of Damascus", "John of Damascus"),
    ("Ambrose", "Ambrose, Saint"),
    ("Vincent of Lérins", "Vincent of Lerins, St"),
    ("John Cassian", "Cassianus, Joannes Eremita"),
    ("Leo the Great", "Leo (popes)"),
    ("Gregory the Great", "Gregory (Popes)"),
    ("Ephraim Syrus", "Ephraem Syrus"),
    ("Aphrahat", "Aphraates"),
];

/// The title of the Britannica's article on him.
pub fn britannica(x: &Author) -> Option<&'static str> {
    BRITANNICA.iter().find(|b| b.0 == x.name).map(|b| b.1)
}

/// Where the article on him is kept.
pub fn key(x: &Author) -> String {
    format!("{}{}", crate::wiki::PERSON, x.name.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-"))
}

/// "About the Author": over the window, for one writer or a volume's several.
/// `work`: the one being read, for when it was written.
pub fn about(ctx: &Rc<Ctx>, id: &str, work: Option<&str>) {
    let all = match work.and_then(|w| of_work(id, w)) {
        Some(one) => vec![one],
        None => of_volume(id),
    };
    if all.is_empty() {
        return;
    }
    let several = all.len() > 1;
    let all_kept = all.iter().all(|x| crate::wiki::load(&key(x)).is_some());
    let nav = adw::NavigationView::new();
    let title = if all.len() == 1 { format!("{} {}", t("About"), all[0].name) } else { t("The Writers in This Volume") };
    if let [one] = all.as_slice() {
        nav.add(&page(ctx, one, id, work, &title));
    } else {
        let list = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
        for x in all {
            let row = adw::ActionRow::builder().title(x.name).subtitle(line(x)).activatable(true).build();
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let (c, n, i) = (ctx.clone(), nav.downgrade(), id.to_string());
            row.connect_activated(move |_| {
                if let Some(n) = n.upgrade() {
                    n.push(&page(&c, x, &i, None, &format!("{} {}", t("About"), x.name)));
                }
            });
            list.append(&row);
        }
        nav.add(&framed(&title, list.upcast_ref()));
    }
    // room for an article, or only for the card and its button
    let tall = all_kept || several;
    let d = adw::Dialog::builder().title(&title).content_width(620).content_height(if tall { TALL } else { 340 }).child(&nav).build();
    d.set_widget_name("about-author");
    if let Some(w) = ctx.window.get() {
        d.present(Some(w));
    }
}

fn framed(title: &str, child: &gtk::Widget) -> adw::NavigationPage {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    for m in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_bottom] {
        m(&body, 24);
    }
    body.set_margin_top(6);
    body.append(child);
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&adw::HeaderBar::new());
    tv.set_content(Some(&gtk::ScrolledWindow::builder().child(&body).hscrollbar_policy(gtk::PolicyType::Never).build()));
    adw::NavigationPage::new(&tv, title)
}

fn page(ctx: &Rc<Ctx>, x: &'static Author, id: &str, work: Option<&str>, title: &str) -> adw::NavigationPage {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    b.append(&label(x.name, &["title-1", "serif"]));
    b.append(&label(&line(x), &["dim-label"]));
    // this work's date, or those of the volume's works that have one
    let dated: Vec<String> = match work {
        Some(w) => written(id, w).map(|d| format!("{}: {} {d}", w.trim_end_matches('.'), t("written"))).into_iter().collect(),
        None => vec![],
    };
    for d in dated {
        let l = label(&d, &[]);
        l.set_widget_name("author-written");
        b.append(&l);
    }
    let art = gtk::Box::new(gtk::Orientation::Vertical, 8);
    art.set_widget_name("author-article");
    b.append(&art);
    article(ctx, x, &art);
    if let Some(title) = britannica(x) {
        let old = gtk::Box::new(gtk::Orientation::Vertical, 8);
        old.set_widget_name("author-britannica");
        b.append(&old);
        let from = crate::wiki::From::Britannica;
        let key = format!("{}{}", key(x), crate::shelf::of_the_old(from));
        let k = key.clone();
        let want = Want {
            short: None,
            key,
            name: format!("{}, Britannica", x.name),
            say: t("What the Encyclopædia Britannica of 1911 says of him. It downloads once and then reads offline."),
            label: t("Get the Article"),
            none: String::new(),
            get: Arc::new(move || crate::wiki::fetch_titled(&k, from, title).map(|_| true)),
            others: None,
        };
        crate::article::kept_or_offered(ctx, &Rc::new(want), &old);
    }
    b.append(&label(&t("Years and dates from Wikipedia. Where it gives none, none is given here."), &["dim-label", "caption"]));
    framed(title, b.upcast_ref())
}

/// The article on him, or the way to get it.
fn article(ctx: &Rc<Ctx>, x: &'static Author, into: &gtk::Box) {
    let want = Want {
        short: None,
        key: key(x),
        name: x.name.to_string(),
        say: t("Read who he was, in Wikipedia’s article with its pictures. It downloads once and then reads offline."),
        label: t("Get the Article"),
        none: String::new(),
        get: Arc::new(move || crate::wiki::fetch(&key(x), x.article).map(|_| true)),
        others: None,
    };
    crate::article::kept_or_offered(ctx, &Rc::new(want), into);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fathers_data::VOLUMES;
    use crate::testutil::{ctx, find_named, gtk_test, has_text, pump};

    #[test]
    fn every_volume_s_writers_are_found_by_its_title() {
        let names = |id| of_volume(id).iter().map(|a| a.name).collect::<Vec<_>>();
        assert_eq!(names("npnf107"), ["Augustine"]);
        assert_eq!(names("anf02"), ["Hermas", "Tatian", "Athenagoras", "Theophilus", "Clement of Alexandria"]);
        assert_eq!(names("npnf213"), ["Gregory the Great", "Ephraim Syrus", "Aphrahat"]);
        // the councils and the anonymous books have none
        let without: Vec<&str> = VOLUMES.iter().map(|v| v.0).filter(|id| of_volume(id).is_empty()).collect();
        assert_eq!(without, ["anf08", "npnf214"]);
        // and every writer is in a volume
        for a in AUTHORS {
            assert!(VOLUMES.iter().any(|v| v.2.contains(a.name)), "{}", a.name);
        }
    }

    #[test]
    fn a_work_has_its_writer_and_its_date_or_none() {
        assert_eq!(of_work("npnf112", "Homilies on First Corinthians.").map(|a| a.name), Some("Chrysostom"));
        assert_eq!(of_work("anf02", "Clement of Alexandria: The Stromata").map(|a| a.name), Some("Clement of Alexandria"));
        assert!(of_work("anf02", "Fragments").is_none(), "not guessed");
        assert_eq!(written("npnf107", "Lectures or Tractates on the Gospel According to St. John."), Some("406–420"));
        assert_eq!(written("npnf107", "Ten Homilies on the First Epistle of John."), Some("407"));
        assert_eq!(written("npnf112", "Homilies on First Corinthians."), None, "its own preface says it isn't known");
        assert_eq!(line(&AUTHORS[0]), "died 165");
    }

    #[test]
    fn the_card_says_who_and_when_and_keeps_the_article() {
        gtk_test(|| {
            let c = ctx();
            let aug = of_volume("npnf107")[0];
            crate::wiki::remove(&key(aug));
            let p = page(&c, aug, "npnf107", Some("Tractates on the Gospel of John."), "About Augustine");
            let w: &gtk::Widget = p.upcast_ref();
            assert!(has_text(w, "354–430 · bishop of Hippo in North Africa"));
            assert_eq!(find_named(w, "author-written").and_downcast::<gtk::Label>().unwrap().text(), "Tractates on the Gospel of John: written 406–420");
            assert!(find_named(w, "author-get").is_some());
            // working offline is said on the card, not behind it
            c.config.borrow_mut().offline = true;
            find_named(w, "author-get").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            assert!(find_named(w, "author-why").is_some_and(|l| l.is_visible()) && has_text(w, "Work offline is on. Turn it off in Preferences to download."));
            c.config.borrow_mut().offline = false;
            // on its way: something moves, and it says how far it is; its
            // words show before the pictures (the owner: "no showing it's active?")
            let dir = crate::wiki::dir().join(key(aug));
            std::fs::create_dir_all(&dir).unwrap();
            let some = |words: &str| serde_json::to_string(&crate::wiki::Article { title: "Augustine of Hippo".into(), url: String::new(), fetched: String::new(), blocks: vec![crate::wiki::Block::Para { markup: words.into() }], from: Default::default(), rev: 0, checked: String::new(), short: false }).unwrap();
            crate::wiki::pretend(&key(aug), Some(crate::wiki::Progress::default()));
            let p = page(&c, aug, "npnf107", None, "About Augustine");
            let win = crate::testutil::in_window(&p);
            let on: &gtk::Widget = p.upcast_ref();
            assert!(find_named(on, "author-coming").is_some() && has_text(on, "Getting the article…"));
            let art = find_named(on, "author-article").unwrap();
            assert!(find_named(&art, "author-get").is_none(), "not asked for twice");
            assert!(find_named(on, "author-britannica").is_some_and(|b| has_text(&b, "Get the Article")), "the other encyclopedia's is there to get");
            std::fs::write(dir.join("text.json"), some("His words.")).unwrap();
            crate::wiki::pretend(&key(aug), Some(crate::wiki::Progress { text: true, done: 5, pictures: 23 }));
            let wait = || {
                std::thread::sleep(std::time::Duration::from_millis(260));
                pump();
            };
            wait();
            assert!(has_text(on, "Getting its pictures: 5 of 23") && has_text(on, "His words."));
            std::fs::write(dir.join("article.json"), some("All of it.")).unwrap();
            crate::wiki::pretend(&key(aug), None);
            wait();
            assert!(has_text(on, "All of it.") && find_named(on, "author-coming").is_none());
            drop(win);
            crate::wiki::remove(&key(aug));
            // once it's kept, it shows, and isn't counted with the Bible's books
            let n = crate::wiki::count(crate::wiki::From::Wikipedia);
            let dir = crate::wiki::dir().join(key(aug));
            std::fs::create_dir_all(&dir).unwrap();
            let art = crate::wiki::Article { title: "Augustine of Hippo".into(), url: "https://en.wikipedia.org/wiki/Augustine_of_Hippo".into(), fetched: "2026-12-25".into(), blocks: vec![crate::wiki::Block::Para { markup: "A <b>theologian</b> and bishop.".into() }], from: Default::default(), rev: 0, checked: String::new(), short: false };
            std::fs::write(dir.join("article.json"), serde_json::to_string(&art).unwrap()).unwrap();
            let p = page(&c, aug, "npnf107", None, "About Augustine");
            pump();
            assert!(has_text(p.upcast_ref(), "A theologian and bishop.") && find_named(&find_named(p.upcast_ref(), "author-article").unwrap(), "author-get").is_none());
            assert_eq!(crate::wiki::count(crate::wiki::From::Wikipedia), n);
            crate::wiki::remove(&key(aug));
        });
    }
}
