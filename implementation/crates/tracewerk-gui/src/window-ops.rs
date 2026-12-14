//! Window command dispatch, clipboard actions, and async workspace operations.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{Context, PathPromptOptions, Window};
use tracewerk_core::LinkRole;
use tracewerk_gui::model::{
    ActiveView, AppCommand, BrowseMode, Clipboard, DashboardTask, PROGRESS_THRESHOLD, SourceOpener,
    TaskStartOutcome, WorkspaceAnalysisRequest, build_editor_invocation, resolve_editor_command,
};

use super::TracewerkWindow;

struct GpuiClipboard<'a, 'b> {
    cx: &'a mut Context<'b, TracewerkWindow>,
}

impl Clipboard for GpuiClipboard<'_, '_> {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.cx
            .write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
        let verified = self
            .cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .is_some_and(|actual| actual == text);
        if verified {
            Ok(())
        } else {
            Err("clipboard unavailable: failed to verify copied text".to_string())
        }
    }
}

struct SystemSourceOpener {
    manifest_path: Option<PathBuf>,
}

impl SourceOpener for SystemSourceOpener {
    fn open(&mut self, path: &std::path::Path, line: u32) -> Result<(), String> {
        if !path.exists() {
            return Err(format!("file not found: {}", path.display()));
        }
        if let Some(cmd_line) = resolve_editor_command(self.manifest_path.as_deref()) {
            let invocation = build_editor_invocation(&cmd_line, path, line)?;
            std::process::Command::new(&invocation.program)
                .args(&invocation.args)
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("failed to launch {}: {e}", invocation.program))
        } else {
            #[cfg(target_os = "linux")]
            let launcher = "xdg-open";
            #[cfg(target_os = "macos")]
            let launcher = "open";
            #[cfg(not(any(target_os = "linux", target_os = "macos")))]
            let launcher = "xdg-open";
            std::process::Command::new(launcher)
                .arg(path)
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("failed to launch {launcher}: {e}"))
        }
    }
}

impl TracewerkWindow {
    pub(super) fn schedule_progress_refresh(&self, op_id: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(PROGRESS_THRESHOLD + Duration::from_millis(5))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.model.is_operation_active(op_id) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn run_analysis(
        &mut self,
        request: WorkspaceAnalysisRequest,
        cx: &mut Context<Self>,
    ) {
        let op_id = request.progress_id();
        self.schedule_progress_refresh(op_id, cx);
        let work = cx.background_executor().spawn(async move { request.run() });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.model.finish_analysis(result);
                Self::sync_app_menus(&this.model, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn start_retry(&mut self, cx: &mut Context<Self>) {
        if let Some(request) = self.model.begin_retry() {
            self.run_analysis(request, cx);
            cx.notify();
        }
    }

    pub(super) fn start_dashboard_task(
        &mut self,
        task: DashboardTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let request = self.model.prepare_start_task(task);
        let op_id = request.progress_id();
        self.schedule_progress_refresh(op_id, cx);
        cx.notify();
        let work = cx.background_executor().spawn(async move { request.run() });
        cx.spawn_in(window, async move |this, cx| {
            let result = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if matches!(
                    this.model.apply_start_task(result),
                    TaskStartOutcome::Opened(_)
                ) {
                    this.sync_focus(window, cx);
                }
                Self::sync_app_menus(&this.model, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn dispatch_command(
        &mut self,
        cmd: AppCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cmd == AppCommand::Reload {
            if let Some(request) = self.model.begin_reload() {
                self.run_analysis(request, cx);
                cx.notify();
            }
            return;
        }
        if cmd == AppCommand::ShowDashboard {
            self.sync_tree_scroll_from_handle();
        }
        let handled = self.model.dispatch(cmd);
        if handled {
            match cmd {
                AppCommand::OpenWorkspace => self.open_chooser(cx),
                AppCommand::Find => {
                    if !matches!(
                        self.model.workspace_view(),
                        ActiveView::Tree | ActiveView::NewId | ActiveView::Revision
                    ) {
                        // Views without the explorer use the visible command bar search.
                        if self.model.dispatch(AppCommand::OpenGlobalJump) {
                            self.global_jump_focus.focus(window, cx);
                        }
                    } else if self.model.has_categories()
                        && self.model.browse_mode() == BrowseMode::Categories
                    {
                        self.category_search_focus.focus(window, cx);
                    } else {
                        self.search_focus.focus(window, cx);
                    }
                }
                AppCommand::OpenGlobalJump => self.global_jump_focus.focus(window, cx),
                AppCommand::NewId => self.draft_title_focus.focus(window, cx),
                AppCommand::CopyId => self.copy_id(cx),
                AppCommand::CopyDefinition => self.copy_definition(cx),
                AppCommand::Quit => cx.quit(),
                AppCommand::SetTheme(_) => self.theme = self.model.theme(),
                _ => {}
            }
            Self::sync_app_menus(&self.model, cx);
            cx.notify();
        }
    }

    pub(super) fn copy_id(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_id_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        cx.notify();
    }

    pub(super) fn copy_trace_card_id(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_trace_card_id_with(&mut clipboard);
        cx.notify();
    }

    pub(super) fn open_trace_card_source(&mut self, cx: &mut Context<Self>) {
        let mut opener = SystemSourceOpener {
            manifest_path: self.model.manifest_path().map(Path::to_path_buf),
        };
        let _ = self.model.open_trace_card_source_with(&mut opener);
        cx.notify();
    }

    pub(super) fn open_repair_location_action(
        &mut self,
        loc: &tracewerk_core::RepairLocation,
        cx: &mut Context<Self>,
    ) {
        let mut opener = SystemSourceOpener {
            manifest_path: self.model.manifest_path().map(Path::to_path_buf),
        };
        let _ = self.model.open_repair_location(loc, &mut opener);
        cx.notify();
    }

    pub(super) fn copy_repair_location_action(
        &mut self,
        loc: &tracewerk_core::RepairLocation,
        cx: &mut Context<Self>,
    ) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_repair_location(loc, &mut clipboard);
        cx.notify();
    }

    pub(super) fn open_matrix_location_action(
        &mut self,
        loc: &tracewerk_core::MatrixLocation,
        cx: &mut Context<Self>,
    ) {
        let mut opener = SystemSourceOpener {
            manifest_path: self.model.manifest_path().map(Path::to_path_buf),
        };
        let _ = self.model.open_matrix_location(loc, &mut opener);
        cx.notify();
    }

    pub(super) fn copy_matrix_citation_action(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_matrix_citation(&mut clipboard);
        cx.notify();
    }

    pub(super) fn export_matrix_csv_action(&mut self, cx: &mut Context<Self>) {
        if let Some(csv) = self.model.export_matrix_csv() {
            let mut clipboard = GpuiClipboard { cx };
            let _ = clipboard.write(&csv);
        }
        cx.notify();
    }

    pub(super) fn copy_definition(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_definition_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        cx.notify();
    }

    pub(super) fn copy_snippet(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_snippet_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        cx.notify();
    }

    pub(super) fn copy_and_close(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_and_close_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        cx.notify();
    }

    pub(super) fn open_new_id_paste_target(&mut self, cx: &mut Context<Self>) {
        let mut opener = SystemSourceOpener {
            manifest_path: self.model.manifest_path().map(Path::to_path_buf),
        };
        let _ = self.model.open_new_id_paste_target_with(&mut opener);
        cx.notify();
    }

    pub(super) fn copy_plain_text(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_plain_text_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        cx.notify();
    }

    pub(super) fn copy_link(&mut self, role: LinkRole, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.copy_link_with(role, &mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        cx.notify();
    }

    pub(super) fn retry_copy(&mut self, cx: &mut Context<Self>) {
        let mut clipboard = GpuiClipboard { cx };
        let _ = self.model.retry_copy_with(&mut clipboard);
        Self::sync_app_menus(&self.model, cx);
        cx.notify();
    }

    pub(super) fn open_chooser(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose the manifest file (tracewerk.toml)".into()),
        });
        cx.spawn(async move |this, cx| {
            let chosen: Option<PathBuf> = match receiver.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            if let Some(path) = chosen {
                this.update(cx, |this, cx| {
                    let request = this.model.begin_open(&path);
                    this.run_analysis(request, cx);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }
}
