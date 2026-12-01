//! One tab of a window, as each of the Mac's window tabs has: one note
//! pane, or two side by side after Split Right (the Mac's `NotePane`s).
//! Each pane has its own reader, editor, Today, Upcoming, Ready, Waiting, board, Epics
//! board and home page, its history and its title; the commands act on the
//! tab's focused pane. The sidebar, git, the inspector and the terminal are
//! the window's.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk::prelude::*;

use crate::board::Board;
use crate::editor::Editor;
use crate::epic_panel::EpicPanel;
use crate::epics::Epics;
use crate::home::HomePage;
use crate::inbox_page::InboxPage;
use crate::reader::Reader;
use crate::today::Today;
use crate::upcoming_page::UpcomingPage;
use crate::updates_page::UpdatesPage;
use crate::work_lists::WorkList;

/// A tab of the bar: its panes side by side in [paned], the bar's page
/// child, and the one the commands act on.
pub(crate) struct Group {
    pub paned: gtk::Paned,
    pub focused: RefCell<Weak<Tab>>,
    pub page: RefCell<Option<adw::TabPage>>,
    /// The side a closed split hid, for the next one.
    pub spare: RefCell<Option<Rc<Tab>>>,
}

impl Group {
    pub fn new() -> Rc<Group> {
        let paned = gtk::Paned::builder()
            .orientation(gtk::Orientation::Horizontal)
            .wide_handle(true)
            // The window keeps its width: a pane gives way, not the window.
            .shrink_start_child(true)
            .shrink_end_child(true)
            .build();
        paned.add_css_class("daftar-split");
        Rc::new(Group { paned, focused: RefCell::new(Weak::new()), page: RefCell::new(None), spare: RefCell::new(None) })
    }

    pub fn is_focused(&self, pane: &Tab) -> bool {
        self.focused.borrow().upgrade().is_some_and(|focused| std::ptr::eq(Rc::as_ptr(&focused), pane))
    }

    /// Is [widget] this tab's page child?
    pub fn holds(&self, widget: Option<&gtk::Widget>) -> bool {
        widget == Some(self.paned.upcast_ref::<gtk::Widget>())
    }
}

/// A note pane: one side of a tab.
pub(crate) struct Tab {
    /// The pane's pages: `empty` (home), `loading`, `reader`, `today`,
    /// `upcoming`, `inbox`, `updates`, `ready`, `waiting`, `board`, `epics`, `editor` and `choose`.
    pub stack: gtk::Stack,
    pub reader: Reader,
    /// The one line above a deprecated or stale concept's text, and
    /// nothing above any other note (`docs/specs/open-knowledge-format.md`).
    pub concept_line: adw::Banner,
    /// The note a deprecated concept was replaced by, which the line opens.
    pub replaced_by: RefCell<Option<String>>,
    /// An epic's status, progress and open tasks, above its note.
    pub epic_panel: EpicPanel,
    pub editor: Rc<Editor>,
    pub today: Rc<Today>,
    pub upcoming: Rc<UpcomingPage>,
    pub inbox: Rc<InboxPage>,
    pub updates: Rc<UpdatesPage>,
    pub board: Rc<Board>,
    pub epics: Rc<Epics>,
    pub ready: Rc<WorkList>,
    pub waiting: Rc<WorkList>,
    pub home: Rc<HomePage>,
    /// Where Back and Forward go, the nearest last.
    pub back: RefCell<Vec<String>>,
    pub forward: RefCell<Vec<String>>,
    /// The title and the subtitle the header shows while the pane has the focus.
    pub title: RefCell<(String, String)>,
    /// The note the title's breadcrumb is the path of; none on home, Today,
    /// the lists and the boards.
    pub crumb: RefCell<Option<String>>,
    /// The tab the pane is in.
    pub group: Rc<Group>,
    /// A note the pane was restored with and has not drawn yet: it is
    /// drawn the first time its tab is chosen, so a window with many tabs
    /// opens as fast as one with one.
    pub pending: RefCell<Option<String>>,
}

impl Tab {
    /// The page on screen: "reader", "editor", "empty", …. Back from the
    /// editor, the stack stays on the closed editor until the page has drawn
    /// the note (`Window::toggle_edit`); that is reading already, so a quick
    /// second Ctrl+E, New Task and the disk's changes go by the note read.
    pub fn showing(&self) -> Option<String> {
        let name = self.stack.visible_child_name()?;
        if name == "editor" && self.editor.path().is_none() {
            return Some("reader".to_string());
        }
        Some(name.into())
    }

    pub fn editing(&self) -> bool {
        self.showing().as_deref() == Some("editor")
    }

    /// The note on screen, in the reader or the editor.
    pub fn current(&self) -> Option<String> {
        match self.showing().as_deref() {
            Some("reader") => self.reader.shown().map(|shown| shown.path),
            Some("editor") => self.editor.path(),
            _ => None,
        }
    }

    /// The note the side panels and the graph are about: the one on screen;
    /// Today, the lists and the boards keep the note read before them; home has none.
    pub fn note_in_view(&self) -> Option<String> {
        self.current()
            .or_else(|| (self.showing().as_deref() != Some("empty")).then(|| self.reader.shown().map(|shown| shown.path)).flatten())
    }

    /// Is this the left pane of its tab?
    pub fn is_start(&self) -> bool {
        self.group.paned.start_child().as_ref() == Some(self.stack.upcast_ref::<gtk::Widget>())
    }
}
