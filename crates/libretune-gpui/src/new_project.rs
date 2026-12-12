//! File › New Project…: the ECU definition, a name, and optionally a tune
//! to start from. One dialog where the other app has two steps; Generate
//! Base Map comes as its own command.
//!
//! A dialog's builder runs on every frame, so what is typed lives in
//! [`NewProjectForm`]; Create makes the project and the workspace opens it.

use std::path::PathBuf;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;
use libretune_backend::ini_repository::IniEntryResponse;

use crate::bridge::BackendHandle;
use crate::look::Lt;
use crate::theme::text;
use crate::ui::{button, menu_row, note, primary_button, select_button};
use crate::workspace::{Opening, Workspace};

pub struct NewProjectForm {
    backend: BackendHandle,
    /// The definitions LibreTune has (its definitions folder); `None`
    /// until listed.
    definitions: Option<Vec<IniEntryResponse>>,
    picked: Option<String>,
    name: Entity<InputState>,
    tune: Option<PathBuf>,
    problem: Option<String>,
    /// Create was pressed: waiting for the backend.
    creating: bool,
}

impl NewProjectForm {
    fn new(backend: BackendHandle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("My engine"));
        name.update(cx, |input, cx| input.focus(window, cx));
        cx.subscribe(&name, |this: &mut Self, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && this.problem.is_some() {
                this.problem = None;
                cx.notify();
            }
        })
        .detach();
        let mut this = Self {
            backend,
            definitions: None,
            picked: None,
            name,
            tune: None,
            problem: None,
            creating: false,
        };
        this.list(None, cx);
        this
    }

    /// List the definitions again; pick `select` (one just imported), or
    /// the only one there is.
    fn list(&mut self, select: Option<String>, cx: &mut Context<Self>) {
        let listed = self.backend.run(|b| async move {
            // Opened at start; again here in case that failed then.
            if b.list_repository_inis().await.is_err() {
                b.init_ini_repository().await?;
            }
            b.list_repository_inis().await
        });
        cx.spawn(async move |this, cx| {
            let result = listed.await.and_then(|r| r.map_err(String::from));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(mut list) => {
                        list.sort_by_key(|d| d.name.to_lowercase());
                        if select.is_some() {
                            this.picked = select;
                        } else if list.len() == 1 {
                            this.picked = Some(list[0].id.clone());
                        }
                        this.definitions = Some(list);
                    }
                    Err(e) => {
                        this.definitions = Some(Vec::new());
                        this.problem = Some(format!("Couldn't list the definitions: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick(&mut self, id: String, cx: &mut Context<Self>) {
        self.picked = Some(id);
        self.problem = None;
        cx.notify();
    }

    /// Import an `.ini` from anywhere into the definitions folder, and pick it.
    fn import_definition(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let path = path.display().to_string();
            let imported = backend
                .run(move |b| async move { b.import_ini(path).await })
                .await
                .and_then(|r| r.map_err(String::from));
            let _ = this.update(cx, |this, cx| match imported {
                Ok(entry) => this.list(Some(entry.id), cx),
                Err(e) => {
                    this.problem = Some(format!("Couldn't import it: {e}"));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn choose_tune(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| {
                        this.tune = Some(path);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    /// What Create would make, or why it can't yet.
    fn checked(&mut self, cx: &mut Context<Self>) -> Option<(String, String, Option<String>)> {
        let name = self.name.read(cx).value().trim().to_string();
        let problem = match (&self.picked, name.is_empty()) {
            (None, _) => Some("Pick the ECU's definition."),
            (_, true) => Some("Give the project a name."),
            _ => None,
        };
        if let Some(p) = problem {
            self.problem = Some(p.into());
            cx.notify();
            return None;
        }
        let tune = self.tune.as_ref().map(|p| p.display().to_string());
        Some((name, self.picked.clone()?, tune))
    }

    fn create(
        &mut self,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.creating {
            return;
        }
        let Some((name, ini, tune)) = self.checked(cx) else {
            return;
        };
        self.creating = true;
        cx.notify();
        let made = self.backend.run(move |b| async move {
            // A project replaces the demo.
            b.set_demo_mode(false).await?;
            b.create_project(name, ini, tune).await
        });
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let result = made.await.and_then(|r| r.map_err(String::from));
            let _ = this.update(cx, |this, cx| {
                this.creating = false;
                match result {
                    Ok(info) => {
                        let _ = handle.update(cx, |_, window, cx| window.close_dialog(cx));
                        // Opened from its folder, so the next start reopens it.
                        let _ =
                            workspace.update(cx, |w, cx| w.open(Opening::Project(info.path), cx));
                    }
                    Err(e) => this.problem = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for NewProjectForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let label = |t: &'static str| {
            div()
                .text_size(lt.text(text::LABEL))
                .text_color(colors.muted)
                .child(t)
        };
        let definitions = self.definitions.clone().unwrap_or_default();
        let shown = match (&self.definitions, &self.picked) {
            (None, _) => "Listing…".to_string(),
            (Some(_), Some(id)) => definitions
                .iter()
                .find(|d| &d.id == id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| id.clone()),
            (Some(list), None) if list.is_empty() => "None yet: import one".into(),
            (Some(_), None) => "Pick a definition…".into(),
        };
        let signature = self
            .picked
            .as_ref()
            .and_then(|id| definitions.iter().find(|d| &d.id == id))
            .map(|d| d.signature.clone());
        let this = cx.entity().downgrade();
        let lt2 = lt.clone();
        let picker = select_button("new-project-ini", shown).dropdown_menu(move |popup, _, _| {
            definitions.iter().fold(popup.max_h(px(360.)), |popup, d| {
                let (this, id) = (this.clone(), d.id.clone());
                popup.item(menu_row(d.name.clone(), &lt2).on_click(move |_, _, cx| {
                    let _ = this.update(cx, |f, cx| f.pick(id.clone(), cx));
                }))
            })
        });
        let tune_label = match &self.tune {
            Some(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            None => "An empty tune (the definition's defaults)".into(),
        };
        v_flex()
            .gap(px(16.))
            .child(
                v_flex()
                    .gap(px(6.))
                    .child(label("ECU definition"))
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(div().flex_1().min_w_0().child(picker))
                            .child(button("new-project-import", "Import .ini…").on_click(
                                cx.listener(|this, _, _, cx| this.import_definition(cx)),
                            )),
                    )
                    .children(signature.map(|s| {
                        div()
                            .font_family(text::NUM_FONT)
                            .text_size(lt.text(text::TINY))
                            .text_color(colors.muted)
                            .child(s)
                    })),
            )
            .child(
                v_flex()
                    .gap(px(6.))
                    .child(label("Project name"))
                    .child(Input::new(&self.name)),
            )
            .child(
                v_flex().gap(px(6.)).child(label("Start from")).child(
                    h_flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(lt.text(text::ROW))
                                .child(tune_label),
                        )
                        .when(self.tune.is_some(), |row| {
                            row.child(button("new-project-no-tune", "Clear").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.tune = None;
                                    cx.notify();
                                },
                            )))
                        })
                        .child(
                            button("new-project-tune", "Tune File…")
                                .on_click(cx.listener(|this, _, _, cx| this.choose_tune(cx))),
                        ),
                ),
            )
            .when(
                self.definitions.as_ref().is_some_and(Vec::is_empty),
                |col| {
                    col.child(note(
                        "LibreTune has no ECU definitions yet. Import the .ini file that \
                         matches your ECU's firmware.",
                        &lt,
                    ))
                },
            )
            .children(self.problem.clone().map(|p| {
                div()
                    .text_size(lt.text(text::SMALL))
                    .text_color(colors.danger)
                    .child(p)
            }))
    }
}

/// Open the New Project dialog over `window`.
pub fn open(
    backend: BackendHandle,
    workspace: WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) {
    let form = cx.new(|cx| NewProjectForm::new(backend, window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let (form2, workspace) = (form.clone(), workspace.clone());
        let creating = form.read(cx).creating;
        dialog
            .w(px(520.))
            .title("New Project")
            .child(form.clone())
            .footer(
                div()
                    .w_full()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        button("new-project-cancel", "Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        primary_button(
                            "new-project-create",
                            if creating { "Creating…" } else { "Create" },
                        )
                        .on_click(move |_, window, cx| {
                            let workspace = workspace.clone();
                            form2.update(cx, |f, cx| f.create(workspace, window, cx));
                        }),
                    ),
            )
    });
}
