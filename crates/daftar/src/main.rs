//! Daftar for Linux: a native app for an Obsidian vault kept in a Git
//! repository. The sister of Daftar for macOS and Daftar for Android.

mod board;
#[cfg(test)]
mod budgets;
mod capture;
mod command_table;
mod conflicts;
mod daftar_cli;
mod day_picker;
mod editor;
mod editor_caret;
mod editor_draw;
mod editor_find;
mod editor_focus;
mod editor_popup;
mod editor_style;
mod editor_view;
mod empty_state;
mod epic_panel;
mod epics;
mod export;
mod feed;
mod files;
mod fonts;
mod graph;
mod history;
mod home;
mod icons;
mod inbox_page;
mod inspector;
mod neovim_session;
mod notifier;
mod page_header;
mod palette;
mod panda;
mod picture_viewer;
mod places;
mod plan_day;
mod preferences;
mod problems_view;
mod properties_form;
mod read_aloud;
mod reader;
mod related;
mod settings;
mod sidebar;
mod sidebar_places;
mod store;
mod style;
mod sync;
mod task_edit;
mod task_rows;
mod terminal;
mod timeline_view;
mod today;
mod upcoming_page;
mod updates_page;
mod vault_change;
mod vault_checks;
mod vault_dialogs;
mod vim_floats;
mod vim_glide;
mod wakatime;
mod watcher;
mod window;
mod work_lists;

use adw::prelude::*;
use gtk::glib;

/// The same id as Daftar for macOS.
const APP_ID: &str = "me.parham1995.notes";

/// A toast showing [text] as it is: a git error's `<branch>` or a note's
/// `&` is text, not Pango markup, which would show nothing.
pub fn toast(text: &str) -> adw::Toast {
    adw::Toast::builder().title(text).use_markup(false).build()
}

/// Runs [action] of the Daftar already running, and answers whether one was:
/// [app] is then remote, and this process has nothing more to do.
fn hand_over(
    app: &(impl IsA<gtk::gio::Application> + IsA<gtk::gio::ActionGroup>),
    action: &str,
    parameter: Option<&glib::Variant>,
) -> bool {
    if app.register(gtk::gio::Cancellable::NONE).is_err() || !app.is_remote() {
        return false;
    }
    app.activate_action(action, parameter);
    if let Some(connection) = app.dbus_connection() {
        let _ = connection.flush_sync(gtk::gio::Cancellable::NONE);
    }
    true
}

fn main() -> glib::ExitCode {
    // `daftar Notes/Inbox.md`, or `daftar Inbox`, opens that note, as
    // `daftar://open?path=` does: for a keybinding in the compositor or a
    // script. The desktop entry gives the link, or a file's address, here too.
    // `daftar --capture` opens Quick Capture from any app: in the running
    // Daftar, or on its own with no window of notes.
    let mut args = std::env::args();
    let program = args.next().unwrap_or_default();
    let open = args.next();
    let capture = open.as_deref() == Some("--capture");
    let open = open.filter(|_| !capture);
    let app = adw::Application::builder().application_id(APP_ID).build();
    let capture_first = std::cell::Cell::new(capture);
    // The launch's note or link is the first window's only: a later launch
    // hands its own over through `app.launch`.
    let first_open = std::cell::RefCell::new(open.clone());
    app.connect_activate(move |app| {
        if capture_first.replace(false) {
            style::install();
            capture::toggle(app);
            return;
        }
        window::Window::present(app, first_open.take());
    });
    let capture_action = gtk::gio::SimpleAction::new("capture", None);
    let handle = app.clone();
    capture_action.connect_activate(move |_, _| capture::toggle(&handle));
    app.add_action(&capture_action);
    // `daftar 'daftar://open?path=epics'` or `daftar Inbox` while Daftar
    // runs: the running app opens it, as a launch with no Daftar running would.
    let launch = gtk::gio::SimpleAction::new("launch", Some(glib::VariantTy::STRING));
    let handle = app.clone();
    launch.connect_activate(move |_, target| window::Window::present(&handle, target.and_then(glib::Variant::get::<String>)));
    app.add_action(&launch);
    let handed = if capture {
        hand_over(&app, "capture", None)
    } else {
        open.as_ref().is_some_and(|open| hand_over(&app, "launch", Some(&open.to_variant())))
    };
    if handed {
        return glib::ExitCode::SUCCESS;
    }
    // Every key is the command table's (docs/specs/commands.json).
    command_table::install_accels(&app);
    let quit = gtk::gio::SimpleAction::new("quit", None);
    let handle = app.clone();
    // Each window closes as its button closes it: the editors save, and the
    // tabs and the reading places are kept. The app ends with the last.
    quit.connect_activate(move |_, _| {
        for window in handle.windows() {
            window.close();
        }
    });
    app.add_action(&quit);
    let about = gtk::gio::SimpleAction::new("about", None);
    let handle = app.clone();
    about.connect_activate(move |_, _| show_about(handle.active_window().as_ref()));
    app.add_action(&about);
    let github = gtk::gio::SimpleAction::new("github", None);
    github.connect_activate(|_, _| {
        let _ = gtk::gio::AppInfo::launch_default_for_uri(REPOSITORY, gtk::gio::AppLaunchContext::NONE);
    });
    app.add_action(&github);
    // A notification's actions: a meeting's web link, or the Today page.
    let open_url = gtk::gio::SimpleAction::new("open-url", Some(glib::VariantTy::STRING));
    open_url.connect_activate(|_, target| {
        let Some(url) = target.and_then(glib::Variant::get::<String>) else { return };
        if url.starts_with("https://") || url.starts_with("http://") {
            let _ = gtk::gio::AppInfo::launch_default_for_uri(&url, gtk::gio::AppLaunchContext::NONE);
        }
    });
    app.add_action(&open_url);
    let today = gtk::gio::SimpleAction::new("today", None);
    let handle = app.clone();
    today.connect_activate(move |_, _| {
        if let Some(window) = handle.active_window() {
            window.present();
            let _ = WidgetExt::activate_action(&window, "win.today", None);
        }
    });
    app.add_action(&today);
    // A meeting notification's prep note, in the window in front.
    let open_note = gtk::gio::SimpleAction::new("open-note", Some(glib::VariantTy::STRING));
    let handle = app.clone();
    open_note.connect_activate(move |_, target| {
        if let Some(window) = handle.active_window() {
            window.present();
            let _ = WidgetExt::activate_action(&window, "win.open-note", target);
        }
    });
    app.add_action(&open_note);
    let new_window = gtk::gio::SimpleAction::new("new-window", None);
    let handle = app.clone();
    new_window.connect_activate(move |_, _| window::Window::present(&handle, None));
    app.add_action(&new_window);
    app.run_with_args(&[program])
}

/// Daftar's website, the same for the three apps.
const WEBSITE: &str = "https://elcuaderno.github.io";

/// The GitHub organisation that publishes Daftar.
const ORGANISATION: &str = "https://github.com/elcuaderno";

/// Daftar for Linux's repository, which Open Daftar on GitHub opens.
const REPOSITORY: &str = "https://github.com/elcuaderno/daftar-linux";

/// What the reading view bundles (`web/package.json`, and the fonts of
/// `web/src/fonts`), each with its licence.
const CREDITS: [(&str, &str); 8] = [
    ("markdown-it", "MIT"),
    ("markdown-it-footnote", "MIT"),
    ("highlight.js", "BSD-3-Clause"),
    ("KaTeX", "MIT"),
    ("Mermaid", "MIT"),
    ("Lucide", "ISC"),
    ("Literata", "OFL-1.1"),
    ("Vazirmatn", "OFL-1.1"),
];

/// About Daftar (`docs/specs/redesign.md`, section 9.2), the same content
/// as on the Mac and the phone: the name, the icon and the version, the
/// line, the publisher and the developer, the links, the licence, the
/// credits, and `daftar-cli`'s version in the debug info when it answers.
fn show_about(parent: Option<&gtk::Window>) {
    let about = adw::AboutDialog::builder()
        .application_name("Daftar")
        .application_icon(APP_ID)
        .version(env!("CARGO_PKG_VERSION"))
        .comments("A Markdown vault in Git, native everywhere.\n\nBy El Cuaderno")
        .developer_name("Parham Alvani")
        .copyright("© 2026 El Cuaderno")
        .website(WEBSITE)
        .license_type(gtk::License::Custom)
        .license(format!("<a href=\"{REPOSITORY}/blob/main/LICENSE\">GPL-3.0</a>"))
        .build();
    about.add_link("Source code", REPOSITORY);
    // A link of its own, not `issue_url`: libadwaita labels that one "Report
    // an Issue", and the three apps say "Report an issue".
    about.add_link("Report an issue", &format!("{REPOSITORY}/issues/new/choose"));
    about.add_link("El Cuaderno on GitHub", ORGANISATION);
    for (name, licence) in CREDITS {
        about.add_legal_section(name, None, gtk::License::Custom, Some(licence));
    }
    about.present(parent);
    // `daftar-cli --version` runs off the main thread: the dialog is up at
    // once, and its debug info comes when the program answers.
    let weak = about.downgrade();
    glib::spawn_future_local(async move {
        let cli = gtk::gio::spawn_blocking(|| {
            daftar_cli::locate()
                .and_then(|program| std::process::Command::new(program).arg("--version").output().ok())
                .filter(|output| output.status.success())
                .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        })
        .await;
        if let (Ok(Some(cli)), Some(about)) = (cli, weak.upgrade()) {
            about.set_debug_info(&cli);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    const TEST_ID: &str = "me.parham1995.notes.HandOverTest";

    /// A second launch hands its argument to the Daftar that runs, which
    /// opens it: a keybinding's `daftar 'daftar://open?path=epics'` works
    /// at any time. Needs a session bus: `dbus-run-session -- cargo test -p
    /// daftar -- --ignored --exact tests::a_launch_is_handed_to_the_running_app`.
    #[test]
    #[ignore = "needs a session bus"]
    fn a_launch_is_handed_to_the_running_app() {
        let app = gtk::gio::Application::new(Some(TEST_ID), gtk::gio::ApplicationFlags::empty());
        if let Ok(argument) = std::env::var("DAFTAR_HAND_OVER") {
            // The second launch, in a process of its own.
            assert!(hand_over(&app, "launch", Some(&argument.to_variant())));
            return;
        }
        let got: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let launch = gtk::gio::SimpleAction::new("launch", Some(glib::VariantTy::STRING));
        let seen = got.clone();
        launch.connect_activate(move |_, target| *seen.borrow_mut() = target.and_then(glib::Variant::get::<String>));
        app.add_action(&launch);
        // The first launch has no one to hand over to.
        assert!(!hand_over(&app, "launch", None));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "tests::a_launch_is_handed_to_the_running_app"])
            .env("DAFTAR_HAND_OVER", "daftar://open?path=epics")
            .spawn()
            .unwrap();
        let context = glib::MainContext::default();
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut status = None;
        while (got.borrow().is_none() || status.is_none()) && Instant::now() < deadline {
            context.iteration(false);
            status = status.or_else(|| child.try_wait().unwrap());
            std::thread::sleep(Duration::from_millis(10));
        }
        if status.is_none() {
            let _ = child.kill();
        }
        let status = child.wait().unwrap();
        assert!(status.success(), "{status:?}");
        assert_eq!(got.borrow().as_deref(), Some("daftar://open?path=epics"));
    }
}
