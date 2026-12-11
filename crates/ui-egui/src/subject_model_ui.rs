//! Hosted, keyboard-accessible local-model setup. Every action is an engine command.
use crate::PhotocraftApp;
use craft::ui::{buttons::Button, contract::Show as _};
use craft::ui::{
    contract::Bind,
    dialog::{DialogId, DialogResult, DialogStack, StackDialog, dialog_id},
    patterns::form_dialogs::FormDialog,
    runtime::env::Label,
};
use photocraft_engine::jobs::{JobId, JobInfo};
use serde_json::{Value, json};
fn label(s: &str) -> Label {
    Label::from(s.to_owned())
}
fn button(ui: &mut egui::Ui, text: &str) -> bool {
    Button::new(label(text)).show(ui).clicked()
}
const KEY: &str = "subjectModelSetup";
#[derive(Clone)]
struct Pending {
    document: u64,
    command: String,
    params: Value,
}
enum Action {
    Choose(String),
    Install,
    Cancel(JobId),
    Unload,
    Remove,
}
struct Answer {
    pending: Option<Pending>,
    classical: bool,
}
struct Setup {
    facts: Value,
    job: Option<JobInfo>,
    actions: Vec<Action>,
    pending: Option<Pending>,
    error: Option<String>,
    dummy: bool,
}
impl StackDialog for Setup {
    type Result = Answer;
    fn id(&self) -> DialogId {
        dialog_id(KEY)
    }
    fn key(&self) -> Option<&str> {
        Some(KEY)
    }
    fn show(&mut self, ui: &mut egui::Ui, _: &DialogStack) -> Option<DialogResult<Answer>> {
        let installed = self.facts["installed"].as_bool() == Some(true);
        let supported = self.facts["supported"].as_bool() == Some(true);
        let running = self.job.as_ref().is_some_and(|j| j.state == "running");
        let mut classical = false;
        let shown = FormDialog::new(label(tl!("Subject Selection Setup")), Bind::bound(&mut self.dummy))
            .ok_label(label(if installed && self.pending.is_some() { tl!("Use model") } else { tl!("Done") }))
            .show(ui, |ui, _form, _| {
                // Keep model, download and ready states the same size. Scale with text;
                // scroll longer errors rather than moving the dialog and its footer.
                let line = ui.text_style_height(&egui::TextStyle::Body);
                let width = (line * 38.0).min((ui.ctx().content_rect().width() - line * 4.0).max(line * 12.0));
                let height = (line * 14.0).min((ui.ctx().content_rect().height() - line * 10.0).max(line * 4.0));
                ui.set_width(width);
                egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(height).show(ui, |ui| {
                    ui.set_min_height(height);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    ui.label(tl!("Download a local model for more accurate subject selection and background removal."));
                    ui.label(tl!("Your images stay on this computer. Nothing is downloaded until you choose Download."));
                    ui.add_space(8.0);
                    let selected = self.facts["model"].as_str().unwrap_or("lite");
                    ui.horizontal(|ui| {
                        ui.label(tl!("Model:"));
                        for (id, name) in [("lite", tl!("Lite (recommended)")), ("full", tl!("Complete"))] {
                            if ui.add_enabled(!running, egui::Button::selectable(selected == id, name)).clicked() && selected != id {
                                self.actions.push(Action::Choose(id.into()));
                            }
                        }
                    });
                    if selected == "full" {
                        ui.label(tl!("Complete uses more memory and may exceed the time budget on CPU. A compatible GPU is recommended."));
                    }
                    if !supported {
                        ui.label(tl!("Local models are not available on this platform."));
                    } else if running {
                        if let Some(job) = &self.job {
                            ui.add(egui::ProgressBar::new(job.progress).text(tl!("Downloading model and components…")));
                            if button(ui, tl!("Cancel download")) {
                                self.actions.push(Action::Cancel(job.id));
                            }
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                        }
                    } else if installed {
                        ui.label(tl!("Ready. The model loads at first use and is reused for later selections."));
                        if self.facts["loaded"].as_bool() == Some(true) && button(ui, tl!("Release model memory")) {
                            self.actions.push(Action::Unload);
                        }
                        if button(ui, tl!("Remove downloaded model")) {
                            self.actions.push(Action::Remove);
                        }
                    } else {
                        let size = self.facts["download_bytes"].as_u64().unwrap_or(0) as f64 / 1_000_000.0;
                        ui.label(crate::i18n::fmt(tl!("Download size: approximately {size} MB"), &[("size", &format!("{size:.0}"))]));
                        if button(ui, tl!("Download")) {
                            self.actions.push(Action::Install);
                        }
                    }
                    if let Some(error) = self.error.as_deref().or_else(|| self.job.as_ref().and_then(|j| j.error.as_deref())) {
                        ui.colored_label(crate::theme::Tokens::get(ui.ctx()).danger, tl!(error));
                    }
                    ui.add_space(8.0);
                    if self.pending.is_some() && !running && !installed && button(ui, tl!("Use built-in selection for now")) {
                        classical = true;
                    }
                });
                true
            });
        if classical {
            return Some(DialogResult::Ok(Answer { pending: self.pending.take(), classical: true }));
        }
        if shown.accepted.is_some() {
            return Some(DialogResult::Ok(Answer { pending: if installed { self.pending.take() } else { None }, classical: false }));
        }
        shown.closed.map(|_| DialogResult::Cancel)
    }
    fn json_fields(&self) -> Option<Value> {
        Some(
            json!({"installed":self.facts["installed"],"supported":self.facts["supported"],"downloading":self.job.as_ref().is_some_and(|j|j.state=="running")}),
        )
    }
}
pub(crate) fn intercept(app: &mut PhotocraftApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    if app.automation_input {
        return None;
    }
    let manage = id == "models.subject.manage";
    if !manage && !matches!(id, "select.subject" | "layer.removeBackground") {
        return None;
    }
    if !manage && (params.get("engine").and_then(Value::as_str) == Some("classical") || app.prefs_rt.subject_models_skip) {
        return None;
    }
    let facts = app.session.execute("models.subject.status", json!({})).ok()?;
    if !manage && (facts["configured"].as_bool() != Some(true) || facts["installed"].as_bool() == Some(true) || app.session.active().is_none()) {
        return None;
    }
    if app.framework.dialogs.get::<Setup>().is_some() {
        return Some(Ok(json!({"dialog":dialog_id(KEY).value()})));
    }
    if let Err(e) = app.session.execute("models.subject.configure", json!({})) {
        return Some(Err(e.to_string()));
    }
    let pending = if manage { None } else { app.session.active().map(|d| Pending { document: d.doc.id.0, command: id.to_owned(), params: params.clone() }) };
    let dialog = app.framework.dialogs.open(Setup { facts, job: None, actions: Vec::new(), pending, error: None, dummy: false });
    Some(Ok(json!({"dialog":dialog.value(),"modelSetup":true})))
}
pub(crate) fn feed(app: &mut PhotocraftApp) {
    if app.framework.dialogs.get::<Setup>().is_none() {
        return;
    }
    let facts = app.session.execute("models.subject.status", json!({})).unwrap_or_else(|_| json!({}));
    let job = app.session.jobs_with_recent().into_iter().rev().find(|j| j.command == "models.subject.install");
    if let Some(setup) = app.framework.dialogs.get_mut::<Setup>() {
        setup.facts = facts;
        setup.job = job;
    }
}
pub(crate) fn take(app: &mut PhotocraftApp) {
    let actions = app.framework.dialogs.get_mut::<Setup>().map(|d| std::mem::take(&mut d.actions)).unwrap_or_default();
    for action in actions {
        let result = match action {
            Action::Choose(model) => app.run("models.subject.choose", json!({"model":model})),
            Action::Install => app.run("models.subject.install", json!({})),
            Action::Cancel(id) => app.run("jobs.cancel", json!({"job":id.0})),
            Action::Unload => app.run("models.subject.unload", json!({})),
            Action::Remove => app.run("models.subject.remove", json!({})),
        };
        if let Some(setup) = app.framework.dialogs.get_mut::<Setup>() {
            setup.error = result.err();
        }
    }
    if let Some(DialogResult::Ok(answer)) = app.framework.dialogs.take::<Setup>() {
        if answer.classical {
            app.prefs_rt.subject_models_skip = true;
        }
        if let Some(mut pending) = answer.pending
            && app.session.active().is_some_and(|d| d.doc.id.0 == pending.document)
        {
            if answer.classical {
                pending.params["engine"] = json!("classical");
            }
            let _ = app.run(&pending.command, pending.params);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;
    use photocraft_engine::Session;
    #[test]
    fn automation_bypasses_setup_without_starting_a_selection() {
        let mut app = PhotocraftApp::new(Session::new(), Services::default());
        app.session.execute("file.new", json!({"width":32,"height":32})).unwrap();
        let document = app.session.active().unwrap().doc.id.0;
        let setup = Setup {
            facts: json!({"supported":true,"installed":false}),
            job: None,
            actions: vec![],
            pending: Some(Pending { document, command: "select.subject".into(), params: json!({}) }),
            error: None,
            dummy: false,
        };
        app.framework.dialogs.open(setup);
        assert!(app.session.active().unwrap().doc.selection.is_none());
        // Automation bypasses prompting rather than trapping command callers in a modal.
        app.automation_input = true;
        assert!(intercept(&mut app, "select.subject", &json!({})).is_none());
        assert!(app.session.active().unwrap().doc.selection.is_none());
    }
    #[test]
    fn setup_exposes_download_and_escape_closes_without_installing() {
        use crate::app::framework::BuildApp as _;
        use egui_kittest::{Harness, kittest::Queryable};
        let mut app = PhotocraftApp::new(Session::new(), Services::default());
        app.framework.dialogs.open(Setup {
            facts: json!({"supported":true,"installed":false,"download_bytes":235000000}),
            job: None,
            actions: vec![],
            pending: None,
            error: None,
            dummy: false,
        });
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 750.0)).with_context(app.ctx().clone()).build_app(
            |ui, app: &mut PhotocraftApp| {
                app.framework.dialogs.run(ui);
            },
            app,
        );
        PhotocraftApp::setup_context(&h.ctx, crate::theme::AppTheme::pro());
        h.run_steps(4);
        assert!(h.get_by_label("Download").rect().is_positive());
        h.get_by_label("Complete").click();
        h.run_steps(2);
        assert!(h.state().framework.dialogs.get::<Setup>().unwrap().actions.iter().any(|a| matches!(a,Action::Choose(model) if model=="full")));
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(h.state().framework.dialogs.get::<Setup>().is_none());
        assert!(h.state().session.jobs_with_recent().is_empty());
    }
    #[test]
    fn setup_footer_stays_in_place_across_models_and_download_states() {
        use crate::app::framework::BuildApp as _;
        use egui_kittest::{Harness, kittest::Queryable};
        let mut app = PhotocraftApp::new(Session::new(), Services::default());
        app.framework.dialogs.open(Setup {
            facts: json!({"supported":true,"installed":true,"model":"lite"}),
            job: None,
            actions: vec![],
            pending: None,
            error: None,
            dummy: false,
        });
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 750.0)).with_context(app.ctx().clone()).build_app(
            |ui, app: &mut PhotocraftApp| {
                app.framework.dialogs.run(ui);
            },
            app,
        );
        PhotocraftApp::setup_context(&h.ctx, crate::theme::AppTheme::pro());
        h.run_steps(4);
        let initial = h.get_by_label("Done").rect();
        for (model, installed, running, loaded) in [
            ("full", true, false, false),
            ("lite", false, false, false),
            ("full", false, false, false),
            ("full", false, true, false),
            ("lite", true, false, true),
        ] {
            let setup = h.state_mut().framework.dialogs.get_mut::<Setup>().unwrap();
            setup.facts = json!({"supported":true,"installed":installed,"model":model,"loaded":loaded,"download_bytes":555000000});
            setup.job = running.then(|| JobInfo {
                id: JobId(1),
                command: "models.subject.install".into(),
                label: "Download".into(),
                document: None,
                state: "running",
                progress: 0.5,
                message: String::new(),
                elapsed_ms: 1.0,
                result: None,
                error: None,
                error_kind: None,
            });
            h.run_steps(4);
            let footer = h.get_by_label("Done").rect();
            assert!(
                footer.min.distance(initial.min) < 1.0 && footer.max.distance(initial.max) < 1.0,
                "footer moved for {model}, installed={installed}, running={running}: {initial:?} -> {footer:?}"
            );
        }
    }
}
