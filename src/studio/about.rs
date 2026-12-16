// Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
//! About BlazeStitch: which version this is and where it lives.
//! (BlazeStitch's own window rather than the system's About panel, whose text
//! can't carry links.)

use crate::app::Studio;
use eframe::egui;
use zigzag::{i18n::tr, tr};

/// BlazeStitch's home: the source, the releases and the issues.
pub const GITHUB_URL: &str = "https://github.com/LordTricker/BlazeStitch";
/// One of BlazeStitch's own releases: built with `BLAZESTITCH_OFFICIAL_BUILD`
/// set, as the release workflow does. Only these look for updates among
/// BlazeStitch's GitHub releases; a copy built from source leaves that alone.
pub const OFFICIAL: bool = match option_env!("BLAZESTITCH_OFFICIAL_BUILD") {
    Some(v) => !v.is_empty(),
    None => false,
};
/// Whether this copy looks for updates: one of BlazeStitch's own releases,
/// but never its tests, which would otherwise call GitHub from every
/// developer's machine.
pub const UPDATES: bool = OFFICIAL && !cfg!(test);
/// Whether this copy talks to an online service (sharing, accounts, Cloud
/// Designs, the font catalogue). BlazeStitch is an independent fork and runs
/// none: the zigzag.diy service belongs to the BlazeStitch project and is never
/// contacted. A server of your own can be named with `BLAZESTITCH_SERVER`.
pub const ONLINE: bool = false;
/// Help › Getting Started: the beginner's guide.
pub const GETTING_STARTED_URL: &str = "https://github.com/LordTricker/BlazeStitch/blob/main/docs/studio.md";
/// Help › Tools Glossary: every tool and stitch type, and how to use them.
pub const TOOLS_GLOSSARY_URL: &str = "https://github.com/LordTricker/BlazeStitch/blob/main/docs/studio.md#drawing-and-editing-shapes";

impl Studio {
    /// The About window.
    pub(crate) fn about_window(&mut self, ctx: &egui::Context) {
        if !self.about {
            return;
        }
        use crate::dialog;
        let mut close = false;
        dialog::show(
            ctx,
            egui::Id::unique("about"),
            dialog::Place::Center,
            |ui| {
                dialog::heading(ui, "BlazeStitch");
                dialog::body(
                    ui,
                    &tr!(
                        "Version {version} · SVG to machine embroidery",
                        version = env!("CARGO_PKG_VERSION")
                    ),
                );
                ui.add_space(crate::theme::space::S);
                if ui
                    .link(egui::RichText::new("github.com/LordTricker/BlazeStitch").size(13.0))
                    .on_hover_text(GITHUB_URL)
                    .clicked()
                {
                    crate::sew::open_url(GITHUB_URL);
                }
                dialog::buttons(ui, |ui| {
                    close = dialog::primary(ui, tr("OK"), true).clicked()
                        || ui.input(|i| {
                            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)
                        });
                });
            },
        );
        if close {
            self.about = false;
        }
    }
}
