use gpui::{Context, Window, div, prelude::*};
use tracewerk_gui::model::{DraftFormView, RevisionImpact, RevisionState};

use super::{TracewerkWindow, color, size};

impl TracewerkWindow {
    pub(super) fn request_revision_impact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(request) = self.model.begin_revision_impact() else {
            return;
        };
        self.schedule_progress_refresh(request.progress_id(), cx);
        cx.notify();
        // Give the loading state a frame before a fast query can replace it with a large list.
        cx.on_next_frame(window, move |_, _, cx| {
            let work = cx.background_executor().spawn(async move { request.run() });
            cx.spawn(async move |this, cx| {
                let result = work.await;
                let _ = this.update(cx, |this, cx| {
                    this.model.finish_revision_impact(result);
                    cx.notify();
                });
            })
            .detach();
        });
    }

    pub(super) fn revision_impact_panel(&self) -> Option<gpui::Stateful<gpui::Div>> {
        let theme = self.theme;
        let mut panel = div()
            .id("revision-impact-report")
            .max_h(size("row-height") * 7.0)
            .flex_none()
            .overflow_y_scroll()
            .child(Self::section_title("Impact", theme));
        let report = match self.model.revision_impact()? {
            RevisionImpact::Loading => {
                return Some(panel.child(Self::caption("Checking impact…", theme)));
            }
            RevisionImpact::Failed(reason) => {
                return Some(panel.child(Self::caption(reason.clone(), theme)));
            }
            RevisionImpact::Ready(report) => report,
        };
        for (heading, requirements) in [
            ("Upstream", &report.upstream),
            ("Downstream", &report.downstream),
        ] {
            panel = panel.child(Self::section_title(heading, theme));
            if requirements.is_empty() {
                panel = panel.child(Self::caption("None", theme));
            }
            for requirement in requirements {
                panel = panel.child(Self::caption(
                    format!("{} {}", requirement.id, requirement.title),
                    theme,
                ));
            }
        }
        for (heading, links) in [
            ("ARCH links", &report.arch_links),
            ("IMPL links", &report.impl_links),
        ] {
            panel = panel.child(Self::section_title(heading, theme));
            if links.is_empty() {
                panel = panel.child(Self::caption("None", theme));
            }
            for link in links {
                panel = panel.child(Self::caption(
                    format!("{} {}:{}", link.target_id, link.file, link.line),
                    theme,
                ));
            }
        }
        panel = panel.child(Self::section_title("VER links", theme));
        if report.ver_links.is_empty() {
            panel = panel.child(Self::caption("None", theme));
        }
        for link in &report.ver_links {
            let location = format!("{} {}:{}", link.target_id, link.file, link.line);
            let text = if let (Some(class), Some(name), Some(outcome)) =
                (&link.classname, &link.name, link.outcome)
            {
                format!("{location} {class}/{name} ({outcome})")
            } else {
                location
            };
            panel = panel.child(Self::caption(text, theme));
        }
        Some(panel)
    }

    pub(super) fn revision_stale_panel(
        &self,
        draft: &DraftFormView,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        if draft.revision_state != Some(RevisionState::Stale) {
            return None;
        }
        let workspace = draft.workspace_version.as_ref()?;
        let theme = self.theme;
        let controls =
            div()
                .flex()
                .items_center()
                .gap(size("space-1"))
                .child(
                    Self::toolbar_button("revision-keep", "Keep draft", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.keep_revision_draft();
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        })),
                )
                .child(
                    Self::toolbar_button("revision-refresh", "Refresh", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let _ = this.model.refresh_revision();
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        })),
                )
                .child(
                    Self::toolbar_button("revision-reconcile", "Reconcile", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let _ = this.model.reconcile_revision();
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        })),
                )
                .child(
                    Self::toolbar_button("revision-discard", "Discard draft", false, true, theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.request_discard_draft();
                            Self::sync_app_menus(&this.model, cx);
                            this.menu_bar.update(cx, |bar, cx| bar.reload(cx));
                            cx.notify();
                        })),
                );
        let draft_note = draft.draft_version.as_ref().map_or("", |v| v.note.as_str());
        let draft_refines = draft
            .draft_version
            .as_ref()
            .map_or(&[][..], |v| v.refines.as_slice());
        let show_note =
            !draft_note.is_empty() || !workspace.note.is_empty() || draft_note != workspace.note;
        let show_refines = !draft_refines.is_empty()
            || !workspace.refines.is_empty()
            || draft_refines != workspace.refines.as_slice();
        let format_note = |note: &str| {
            if note.is_empty() {
                "note: (none)".to_string()
            } else {
                format!("note: {note}")
            }
        };
        let format_refines = |refs: &[String]| {
            if refs.is_empty() {
                "REF: (none)".to_string()
            } else {
                format!("REF: {}", refs.join(", "))
            }
        };
        let columns = div()
            .flex()
            .gap(size("space-2"))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(size("space-1"))
                    .child(Self::section_title("Draft", theme))
                    .child(Self::caption(draft.title.clone(), theme))
                    .child(Self::caption(draft.description.clone(), theme))
                    .children(show_note.then(|| Self::caption(format_note(draft_note), theme)))
                    .children(
                        show_refines.then(|| Self::caption(format_refines(draft_refines), theme)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(size("space-1"))
                    .child(Self::section_title("Workspace version", theme))
                    .child(Self::caption(workspace.title.clone(), theme))
                    .child(Self::caption(workspace.description.clone(), theme))
                    .children(show_note.then(|| Self::caption(format_note(&workspace.note), theme)))
                    .children(
                        show_refines
                            .then(|| Self::caption(format_refines(&workspace.refines), theme)),
                    ),
            );
        Some(
            div()
                .flex()
                .flex_col()
                .gap(size("space-1"))
                .px(size("space-2"))
                .py(size("space-1"))
                .bg(color("bg-2", theme))
                .border_1()
                .border_color(color("line-strong", theme))
                .rounded(size("radius-sm"))
                .child(columns)
                .child(controls),
        )
    }
}
