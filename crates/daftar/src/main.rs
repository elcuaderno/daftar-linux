//! Daftar for Linux: a native app for an Obsidian vault kept in a Git
//! repository. The sister of Daftar for macOS and Daftar for Android.

mod board;
mod capture;
mod conflicts;
mod daftar_cli;
mod day_picker;
mod editor;
mod editor_caret;
mod editor_draw;
mod editor_focus;
mod editor_popup;
mod editor_style;
mod editor_view;
mod empty_state;
mod epic_panel;
mod epics;
mod export;
mod files;
mod graph;
mod history;
mod home;
mod inspector;
mod neovim_session;
mod notifier;
mod page_header;
mod palette;
mod picture_viewer;
mod places;
mod preferences;
mod problems_view;
mod properties_form;
mod read_aloud;
mod reader;
mod related;
mod settings;
mod sidebar;
mod store;
mod style;
mod sync;
mod task_edit;
mod task_rows;
mod terminal;
mod timeline_view;
mod today;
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
    // `daftar://open?path=` does on the Mac: for a keybinding in the
    // compositor or a script.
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
    app.set_accels_for_action("win.history", &["<Ctrl><Alt>y"]);
    app.set_accels_for_action("win.read-aloud", &["<Ctrl><Alt>r"]);
    app.set_accels_for_action("win.export-pdf", &["<Ctrl><Shift>e"]);
    app.set_accels_for_action("win.clip", &["<Ctrl><Shift>l"]);
    app.set_accels_for_action("win.random-note", &["<Ctrl><Shift>r"]);
    // A tab closes, and the last one closes the window. Ctrl+Tab, Ctrl+Page
    // Up and Down and Alt+1 to 9 are the tab view's own.
    app.set_accels_for_action("win.close-tab", &["<Ctrl>w"]);
    app.set_accels_for_action("win.new-tab", &["<Ctrl>t"]);
    app.set_accels_for_action("win.new-task", &["<Ctrl><Alt>t"]);
    app.set_accels_for_action("win.split", &["<Ctrl>backslash"]);
    app.set_accels_for_action("win.other-pane", &["<Ctrl><Alt>backslash"]);
    app.set_accels_for_action("win.find", &["<Ctrl>f"]);
    app.set_accels_for_action("win.find-next", &["<Ctrl>g"]);
    app.set_accels_for_action("win.find-previous", &["<Ctrl><Shift>g"]);
    app.set_accels_for_action("win.quick-open", &["<Ctrl>p", "<Ctrl>o"]);
    app.set_accels_for_action("win.search", &["<Ctrl><Shift>f"]);
    app.set_accels_for_action("win.open-vault", &["<Ctrl><Shift>o"]);
    app.set_accels_for_action("win.home", &["<Ctrl><Shift>d", "<Alt>Home"]);
    app.set_accels_for_action("win.today", &["<Ctrl>1"]);
    app.set_accels_for_action("win.board", &["<Ctrl>2"]);
    app.set_accels_for_action("win.periodic", &["<Ctrl>3"]);
    // Ctrl+4 is kept for the weekly review (docs/specs/weekly-review.md).
    app.set_accels_for_action("win.ready", &["<Ctrl>5"]);
    app.set_accels_for_action("win.waiting", &["<Ctrl>6"]);
    app.set_accels_for_action("win.epics", &["<Ctrl>7"]);
    app.set_accels_for_action("win.scratchpad", &["<Ctrl><Alt>s"]);
    app.set_accels_for_action("win.show-hidden", &["<Ctrl><Shift>period", "<Ctrl>greater"]);
    app.set_accels_for_action("win.periodic-previous", &["<Ctrl><Alt>Left"]);
    app.set_accels_for_action("win.periodic-next", &["<Ctrl><Alt>Right"]);
    app.set_accels_for_action("win.replace-key", &["<Ctrl><Shift>h"]);
    // The file commands act on the note on screen: an empty target.
    app.set_accels_for_action("win.new-note::", &["<Ctrl>n"]);
    app.set_accels_for_action("win.new-folder::", &["<Ctrl><Shift>n"]);
    app.set_accels_for_action("win.rename::", &["F2", "<Ctrl>r"]);
    app.set_accels_for_action("win.bookmark::", &["<Ctrl>d"]);
    app.set_accels_for_action("win.extract", &["<Ctrl><Alt>x"]);
    app.set_accels_for_action("win.inspector", &["<Ctrl><Alt>i"]);
    app.set_accels_for_action("win.commands", &["<Ctrl><Shift>p"]);
    app.set_accels_for_action("win.preferences", &["<Ctrl>comma"]);
    app.set_accels_for_action("win.graph", &["<Ctrl><Alt>g"]);
    app.set_accels_for_action("win.terminal", &["<Ctrl>grave"]);
    app.set_accels_for_action("win.edit", &["<Ctrl>e"]);
    app.set_accels_for_action("win.problems", &["<Ctrl><Shift>m"]);
    app.set_accels_for_action("win.format-note", &["<Ctrl><Alt><Shift>f"]);
    app.set_accels_for_action("win.save", &["<Ctrl>s"]);
    app.set_accels_for_action("win.sync", &["<Ctrl><Shift>s"]);
    app.set_accels_for_action("win.back", &["<Ctrl>bracketleft", "<Alt>Left"]);
    app.set_accels_for_action("win.forward", &["<Ctrl>bracketright", "<Alt>Right"]);
    app.set_accels_for_action("win.bigger-text", &["<Ctrl>plus", "<Ctrl>equal"]);
    app.set_accels_for_action("win.smaller-text", &["<Ctrl>minus"]);
    app.set_accels_for_action("win.actual-size", &["<Ctrl>0"]);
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
    app.set_accels_for_action("app.quit", &["<Ctrl>q"]);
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
    app.set_accels_for_action("app.new-window", &["<Ctrl><Alt>n"]);
    app.run_with_args(&[program])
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
