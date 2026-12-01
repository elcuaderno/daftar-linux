//! The one header of a work page (`docs/specs/redesign.md`, section 12):
//! the title, a one-line summary of the counts under it, and the page's
//! controls at the right, the view switch first. An `adw::WrapBox` holds the
//! two blocks, so a narrow page puts the controls under the summary,
//! aligned to the start. No icon before the title: the sidebar's row has it.

use adw::prelude::*;

pub struct PageHeader {
    pub widget: adw::WrapBox,
    summary: gtk::Label,
    controls: gtk::Box,
}

impl PageHeader {
    /// A header titled [title]; [about], the page's longer sentence, is the title's tooltip.
    pub fn new(title: &str, about: Option<&str>) -> PageHeader {
        let title = gtk::Label::builder().label(title).xalign(0.0).css_classes(["title-2"]).build();
        title.set_tooltip_text(about);
        title.set_accessible_role(gtk::AccessibleRole::Heading);
        // It never wraps: cut with an ellipsis, its whole text the tooltip.
        let summary = gtk::Label::builder()
            .xalign(0.0)
            .single_line_mode(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["dim-label"])
            .build();
        let titles = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).valign(gtk::Align::Center).build();
        titles.append(&title);
        titles.append(&summary);
        let controls = gtk::Box::builder().spacing(6).valign(gtk::Align::Center).visible(false).build();
        let widget = adw::WrapBox::builder()
            .child_spacing(12)
            .line_spacing(8)
            .justify(adw::JustifyMode::Spread)
            .justify_last_line(true)
            .css_classes(["daftar-page-header"])
            .build();
        widget.append(&titles);
        widget.append(&controls);
        PageHeader { widget, summary, controls }
    }

    /// The line under the title.
    pub fn set_summary(&self, text: &str) {
        self.summary.set_label(text);
        self.summary.set_tooltip_text(Some(text));
    }

    /// The line under the title, for a test.
    #[cfg(test)]
    pub fn summary(&self) -> &gtk::Label {
        &self.summary
    }

    /// A control at the right, after those added before.
    pub fn add(&self, control: &impl IsA<gtk::Widget>) {
        self.controls.append(control);
        self.controls.set_visible(true);
    }

    /// The block of controls, for a test of where it is laid out.
    #[cfg(test)]
    pub fn controls(&self) -> &gtk::Box {
        &self.controls
    }
}

/// Every widget under [root], for the view tests.
#[cfg(test)]
pub fn descendants(root: &gtk::Widget) -> Vec<gtk::Widget> {
    let mut found = Vec::new();
    let mut child = root.first_child();
    while let Some(widget) = child {
        found.push(widget.clone());
        found.extend(descendants(&widget));
        child = widget.next_sibling();
    }
    found
}
