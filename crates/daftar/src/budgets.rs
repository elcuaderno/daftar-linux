//! The budgets of the pages a person waits on, on a made-up vault of 3,000
//! notes with areas and about 7,000 tasks (`docs/specs/look.md`: a page
//! changes in one frame's work, then fills): how long each takes to draw on
//! the main thread, and how many widgets it makes before the first frame.
//! Needs a display: `xvfb-run -a cargo test -p daftar -- --ignored budgets`.

use std::fmt::Write as _;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;

use daftar_core::{Day, SearchIndex, Vault};

use crate::board::{Board, Handlers};
use crate::store::VaultStore;
use crate::task_rows::RowActions;

/// A vault of [notes] notes in twelve folders, four areas with their task
/// notes, and up to four tasks a note: overdue, slipped, in progress, due
/// ahead, done and undated, from a fixed seed.
pub(crate) fn vault(notes: usize) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let folders = [
        "Clients/Acme",
        "Clients/Globex",
        "Career",
        "Personal",
        "Learning/Rust",
        "Notes",
        "Projects/Alpha",
        "Projects/Beta",
        "Travel",
        "Books",
        "Learning/GTK",
        "Archive",
    ];
    let words = ["plan", "review", "write", "ship", "call", "email", "draft", "fix", "test", "read", "design", "order"];
    let today = Day::today();
    let mut seed: u64 = 7;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).unwrap() % n
    };
    for i in 0..notes {
        let folder = folders[i % folders.len()];
        let mut text = format!("# Note {i}\n\nSee [[Note {}]] and [[Note {}]].\n\n## Tasks\n\n", next(notes), next(notes));
        for _ in 0..next(5) {
            let what = format!("{} {} {}", words[next(12)], words[next(12)], words[next(12)]);
            let line = match next(10) {
                0 | 1 => format!("- [ ] {what} 📅 {}", today.adding_days(-(next(5) as i64))),
                2 | 3 => format!("- [ ] {what} ⏳ {}", today.adding_days(-1 - next(5) as i64)),
                4 => format!("- [/] {what}"),
                5 | 6 => format!("- [ ] {what} 📅 {}", today.adding_days(1 + next(9) as i64)),
                7 => format!("- [x] {what} ✅ {}", today.adding_days(-1 - next(20) as i64)),
                _ => format!("- [ ] {what}"),
            };
            writeln!(text, "{line}").unwrap();
        }
        let file = root.path().join(format!("{folder}/Note {i}.md"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let mut toml = String::new();
    for (id, folder) in [("acme", "Clients/Acme"), ("globex", "Clients/Globex"), ("jobs", "Career"), ("home", "Personal")] {
        writeln!(toml, "[areas.{id}]\nfolders = [\"{folder}\"]\n").unwrap();
    }
    std::fs::write(root.path().join(".daftar.toml"), toml).unwrap();
    std::fs::write(root.path().join("Scratchpad.md"), format!("## {today}\n\n- Call the bank\n- An idea\n")).unwrap();
    root
}

fn store_of(root: &tempfile::TempDir) -> Rc<VaultStore> {
    let index = Vault::index(root.path(), None);
    Rc::new(VaultStore::new(root.path().to_path_buf(), index, std::sync::Arc::new(SearchIndex::new())))
}

fn actions() -> RowActions {
    RowActions { open: Rc::new(|_, _| {}), toggle: Rc::new(|_, _, _| {}), edit: Rc::new(|_, _| {}) }
}

/// How long [work] takes, the best of five, so a slow first run (fonts,
/// the icon theme) does not count.
fn timed(mut work: impl FnMut()) -> Duration {
    (0..5)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed()
        })
        .min()
        .unwrap()
}

/// A page's budget in a debug build, on a busy machine: a quiet one draws
/// each page in about 25 ms (the board in 130, Today after a change in 75),
/// where Today took 720 ms and Ready 1.4 s before the rows past the first
/// screens were left to idle time. A loaded host makes these ten times
/// slower (Today 210 ms, the board 550 ms, in a container on a Mac running
/// other builds). The widget counts are the guard that does not depend on load.
const PAGE: Duration = Duration::from_millis(500);

fn widgets(root: &impl IsA<gtk::Widget>) -> usize {
    crate::page_header::descendants(root.upcast_ref()).len()
}

/// The pages draw what fills the first screens at once and the rest a
/// batch at a time while the main loop is idle: the widgets each makes
/// before its first frame stay few, whatever the vault holds, and the
/// time stays in a frame's budget (in a debug build, three frames).
#[test]
#[ignore = "needs a display"]
fn budgets_of_the_pages_on_a_vault_of_3000_notes() {
    gtk::init().unwrap();
    adw::init().unwrap();
    let root = vault(3000);
    let store = store_of(&root);
    let tasks = store.listed_tasks().len();
    let mut report = format!("{tasks} tasks\n");
    let mut over: Vec<String> = Vec::new();

    let today = crate::today::Today::new(|_, _| {}, |_, _, _| {}, |_, _| {});
    let took = timed(|| today.show(&store, ""));
    let made = widgets(&today.widget);
    writeln!(report, "Today: {took:?}, {made} widgets").unwrap();
    if made >= 3_000 || took > PAGE {
        over.push(format!("Today made {made} widgets in {took:?}"));
    }

    // After an edit the store works the tasks out again: the page the
    // person waits on then is this one, not the warm one above.
    let took = timed(|| {
        store.forget_listed();
        today.show(&store, "");
    });
    writeln!(report, "Today after a change: {took:?}").unwrap();
    if took > PAGE {
        over.push(format!("Today after a change took {took:?}"));
    }

    let ready = crate::work_lists::WorkList::new(crate::work_lists::List::Ready, actions());
    let took = timed(|| ready.show(&store));
    let made = widgets(&ready.widget);
    writeln!(report, "Ready: {took:?}, {made} widgets").unwrap();
    if made >= 3_000 || took > PAGE {
        over.push(format!("Ready made {made} widgets in {took:?}"));
    }
    let took = timed(|| {
        store.forget_listed();
        ready.show(&store);
    });
    writeln!(report, "Ready after a change: {took:?}").unwrap();
    if took > PAGE {
        over.push(format!("Ready after a change took {took:?}"));
    }

    let upcoming = crate::upcoming_page::UpcomingPage::new(actions());
    let took = timed(|| upcoming.show(&store));
    let made = widgets(&upcoming.widget);
    writeln!(report, "Upcoming: {took:?}, {made} widgets").unwrap();
    if made >= 3_000 || took > PAGE {
        over.push(format!("Upcoming made {made} widgets in {took:?}"));
    }

    let none: crate::board::AtLine = Rc::new(|_, _| {});
    let board = Board::new(Handlers {
        open: none.clone(),
        toggle: Rc::new(|_, _, _| {}),
        edit: none.clone(),
        moved: Rc::new(|_, _| {}),
        id: none.clone(),
        block: none,
    });
    let took = timed(|| board.show(store.clone()));
    let made = widgets(&board.widget);
    writeln!(report, "Board: {took:?}, {made} widgets").unwrap();
    if made >= 2_500 || took > PAGE * 2 {
        over.push(format!("the board made {made} widgets in {took:?}"));
    }

    // After a change: the tasks and the work items are worked out again.
    let took = timed(|| {
        store.forget_listed();
        crate::sidebar_places::counts(&store, None);
    });
    writeln!(report, "Sidebar counts: {took:?}").unwrap();
    if took > PAGE {
        over.push(format!("the sidebar's counts took {took:?}"));
    }

    let took = timed(|| {
        daftar_core::settings_panes::find("sync", daftar_core::settings::Platform::Linux);
    });
    writeln!(report, "Settings search: {took:?}").unwrap();
    if took > Duration::from_millis(20) {
        over.push(format!("a settings search took {took:?}"));
    }
    eprintln!("{report}");
    assert!(over.is_empty(), "{over:?}");
}
