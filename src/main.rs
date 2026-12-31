use gpui::{
    div, prelude::*, px, rgb, size, App, Bounds, Context, MouseButton, MouseUpEvent, Render,
    SharedString, Task, Window, WindowBounds, WindowOptions,
};
use gpui_platform::application;
use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf, process::Command};

const BG: u32 = 0x0b0e13;
const PANEL: u32 = 0x121720;
const PANEL_ALT: u32 = 0x171d28;
const BORDER: u32 = 0x273140;
const TEXT: u32 = 0xf2f5f8;
const MUTED: u32 = 0x8e9aaa;
const CYAN: u32 = 0x65d9c8;
const AMBER: u32 = 0xf3b85b;
const RED: u32 = 0xff7d7d;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Overview,
    Decide,
    Enforce,
    Split,
    Land,
    Improve,
}

#[derive(Clone, Serialize, Deserialize)]
struct Ticket {
    title: String,
    meta: String,
    stage: String,
    progress: u8,
}

#[derive(Clone, Serialize, Deserialize)]
struct Activity {
    stage: String,
    message: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct BuilderWorkspace {
    name: String,
    path: String,
    status: String,
    #[serde(default)]
    check_status: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct CheckDefinition {
    name: String,
    program: String,
    args: Vec<String>,
    required: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct CheckResult {
    name: String,
    status: String,
    output: String,
}

#[derive(Serialize, Deserialize)]
struct PersistedState {
    tickets: Vec<Ticket>,
    selected_ticket: usize,
    run_step: usize,
    notice: String,
    #[serde(default)]
    activity: Vec<Activity>,
    #[serde(default)]
    workspace: String,
    #[serde(default)]
    git_branch: String,
    #[serde(default)]
    git_changes: usize,
    #[serde(default)]
    git_clean: bool,
    #[serde(default)]
    diff_preview: String,
    #[serde(default)]
    builders: Vec<BuilderWorkspace>,
    #[serde(default)]
    checks: Vec<CheckDefinition>,
    #[serde(default)]
    check_results: Vec<CheckResult>,
}

struct SoftwareFactoryApp {
    section: Section,
    tickets: Vec<Ticket>,
    selected_ticket: usize,
    run_step: usize,
    notice: String,
    activity: Vec<Activity>,
    workspace: String,
    git_branch: String,
    git_changes: usize,
    git_clean: bool,
    diff_preview: String,
    builders: Vec<BuilderWorkspace>,
    checks: Vec<CheckDefinition>,
    check_results: Vec<CheckResult>,
    check_running: bool,
    check_task: Option<Task<()>>,
}

impl SoftwareFactoryApp {
    fn defaults() -> Self {
        Self {
            section: Section::Overview,
            tickets: vec![
                Ticket {
                    title: "Make lander reject flaky checks".into(),
                    meta: "SF-104 · 4 changes · 2 builders".into(),
                    stage: "Review room".into(),
                    progress: 72,
                },
                Ticket {
                    title: "Document the release gate contract".into(),
                    meta: "SF-103 · 2 changes · 1 builder".into(),
                    stage: "Enforce".into(),
                    progress: 48,
                },
                Ticket {
                    title: "A/B test the concise agent brief".into(),
                    meta: "SF-101 · experiment · blind judge".into(),
                    stage: "Improve".into(),
                    progress: 31,
                },
            ],
            selected_ticket: 0,
            run_step: 0,
            notice: "All gates green · last run 2m 38s ago".into(),
            activity: vec![
                Activity {
                    stage: "LAND".into(),
                    message: "All platform gates passed for SF-104".into(),
                },
                Activity {
                    stage: "REVIEW".into(),
                    message: "Blind reviewers agreed on the safer patch".into(),
                },
                Activity {
                    stage: "DECIDE".into(),
                    message: "Release gate contract added to decision memory".into(),
                },
            ],
            workspace: env::var_os("FORGEFLOW_WORKSPACE")
                .map(PathBuf::from)
                .or_else(|| env::current_dir().ok())
                .unwrap_or_default()
                .display()
                .to_string(),
            git_branch: "unknown".into(),
            git_changes: 0,
            git_clean: true,
            diff_preview: "No diff loaded. Refresh Git to inspect the current worktree.".into(),
            builders: Vec::new(),
            checks: vec![
                CheckDefinition {
                    name: "cargo check".into(),
                    program: "cargo".into(),
                    args: vec!["+nightly".into(), "check".into(), "--quiet".into()],
                    required: true,
                },
                CheckDefinition {
                    name: "cargo test".into(),
                    program: "cargo".into(),
                    args: vec!["+nightly".into(), "test".into(), "--quiet".into()],
                    required: true,
                },
                CheckDefinition {
                    name: "cargo fmt".into(),
                    program: "cargo".into(),
                    args: vec!["fmt".into(), "--all".into(), "--".into(), "--check".into()],
                    required: false,
                },
            ],
            check_results: vec![
                CheckResult {
                    name: "cargo check".into(),
                    status: "NOT RUN".into(),
                    output: String::new(),
                },
                CheckResult {
                    name: "cargo test".into(),
                    status: "NOT RUN".into(),
                    output: String::new(),
                },
                CheckResult {
                    name: "cargo fmt".into(),
                    status: "NOT RUN".into(),
                    output: String::new(),
                },
            ],
            check_running: false,
            check_task: None,
        }
    }

    fn state_path() -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        let base = env::var_os("LOCALAPPDATA").map(PathBuf::from);

        #[cfg(target_os = "macos")]
        let base = env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
        });

        #[cfg(target_os = "linux")]
        let base = env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| {
            env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
        });

        base.map(|path| path.join("ForgeFlow").join("state.json"))
    }

    fn load() -> Self {
        let defaults = Self::defaults();
        let Some(path) = Self::state_path() else {
            return defaults;
        };

        let Ok(contents) = fs::read_to_string(path) else {
            return defaults;
        };
        let Ok(saved) = serde_json::from_str::<PersistedState>(&contents) else {
            return defaults;
        };

        let mut app = defaults;
        if !saved.tickets.is_empty() {
            app.tickets = saved.tickets;
        }
        app.selected_ticket = saved
            .selected_ticket
            .min(app.tickets.len().saturating_sub(1));
        app.run_step = saved.run_step % 4;
        if !saved.notice.is_empty() {
            app.notice = saved.notice;
        }
        if !saved.activity.is_empty() {
            app.activity = saved.activity;
        }
        if !saved.workspace.is_empty() {
            app.workspace = saved.workspace;
        }
        if !saved.git_branch.is_empty() {
            app.git_branch = saved.git_branch;
            app.git_changes = saved.git_changes;
            app.git_clean = saved.git_clean;
        }
        if !saved.diff_preview.is_empty() {
            app.diff_preview = saved.diff_preview;
        }
        app.builders = saved.builders;
        if !saved.checks.is_empty() {
            app.checks = saved.checks;
        }
        if !saved.check_results.is_empty() {
            app.check_results = saved.check_results;
        }
        for builder in &mut app.builders {
            if builder.check_status.is_empty() {
                builder.check_status = "NOT RUN".into();
            }
        }
        app
    }

    fn record_activity(&mut self, stage: &str, message: impl Into<String>) {
        self.activity.push(Activity {
            stage: stage.into(),
            message: message.into(),
        });
        if self.activity.len() > 8 {
            self.activity.remove(0);
        }
    }

    fn save(&self) {
        let Some(path) = Self::state_path() else {
            return;
        };
        let Some(parent) = path.parent() else {
            return;
        };
        if fs::create_dir_all(parent).is_err() {
            return;
        }

        let state = PersistedState {
            tickets: self.tickets.clone(),
            selected_ticket: self.selected_ticket,
            run_step: self.run_step,
            notice: self.notice.clone(),
            activity: self.activity.clone(),
            workspace: self.workspace.clone(),
            git_branch: self.git_branch.clone(),
            git_changes: self.git_changes,
            git_clean: self.git_clean,
            diff_preview: self.diff_preview.clone(),
            builders: self.builders.clone(),
            checks: self.checks.clone(),
            check_results: self.check_results.clone(),
        };
        let Ok(json) = serde_json::to_string_pretty(&state) else {
            return;
        };

        // Replace the file explicitly because Windows does not rename over an
        // existing destination the way Unix platforms do.
        let temp_path = path.with_extension("json.tmp");
        if fs::write(&temp_path, json).is_ok() {
            let _ = fs::remove_file(&path);
            let _ = fs::rename(temp_path, path);
        }
    }

    fn select(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        cx.notify();
    }

    fn select_overview(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Section::Overview, cx);
    }
    fn select_decide(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Section::Decide, cx);
    }
    fn select_enforce(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Section::Enforce, cx);
    }
    fn select_split(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Section::Split, cx);
    }
    fn select_land(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Section::Land, cx);
    }
    fn select_improve(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Section::Improve, cx);
    }

    fn run_factory(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.run_step = (self.run_step + 1) % 4;
        let labels = [
            "Factory queued · waiting for builders",
            "Builders complete · opening blind review",
            "Reviewers agree · cross-platform gates running",
            "Landed safely · memory updated",
        ];
        self.notice = labels[self.run_step].into();
        let (stage, progress) = match self.run_step {
            1 => ("Building", 28),
            2 => ("Review room", 68),
            3 => ("Landed", 100),
            _ => ("Queued", 8),
        };
        if let Some(ticket) = self.tickets.get_mut(self.selected_ticket) {
            ticket.stage = stage.into();
            ticket.progress = progress;
        }
        self.record_activity(
            match self.run_step {
                1 => "SPLIT",
                2 => "REVIEW",
                3 => "LAND",
                _ => "DECIDE",
            },
            labels[self.run_step],
        );
        self.save();
        cx.notify();
    }

    fn refresh_git(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let workspace = PathBuf::from(&self.workspace);
        let result = Command::new("git")
            .args(["status", "--short", "--branch"])
            .current_dir(&workspace)
            .output();

        match result {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout);
                let mut lines = text.lines();
                let branch_line = lines.next().unwrap_or("## unknown");
                self.git_branch = branch_line
                    .strip_prefix("## ")
                    .unwrap_or(branch_line)
                    .split("...")
                    .next()
                    .unwrap_or("unknown")
                    .to_string();
                self.git_changes = lines.filter(|line| !line.trim().is_empty()).count();
                self.git_clean = self.git_changes == 0;
                self.notice = if self.git_clean {
                    format!("Git clean · {}", self.git_branch)
                } else {
                    format!("Git needs attention · {} changed file(s)", self.git_changes)
                };
                self.record_activity(
                    "LAND",
                    if self.git_clean {
                        format!("Git clean on {}", self.git_branch)
                    } else {
                        format!(
                            "{} changed file(s) on {}",
                            self.git_changes, self.git_branch
                        )
                    },
                );
            }
            Ok(output) => {
                let detail = String::from_utf8_lossy(&output.stderr)
                    .trim()
                    .chars()
                    .take(180)
                    .collect::<String>();
                self.notice = "Git status failed · verify this is a repository".into();
                self.record_activity(
                    "LAND",
                    if detail.is_empty() {
                        "Git status failed".into()
                    } else {
                        format!("Git status failed: {detail}")
                    },
                );
            }
            Err(error) => {
                self.notice = "Could not start git · install Git to enable land checks".into();
                self.record_activity("LAND", format!("Could not start git: {error}"));
            }
        }

        self.save();
        cx.notify();
    }

    fn finish_split_if_ready(&mut self) {
        let all_ready = self.builders.len() >= 2
            && self.builders.iter().all(|builder| {
                builder.status.starts_with("READY") && builder.check_status.starts_with("GREEN")
            });
        if !all_ready {
            return;
        }

        let mut announce = false;
        if let Some(ticket) = self.tickets.get_mut(self.selected_ticket) {
            if ticket.progress < 100 && ticket.stage != "Landed" {
                if ticket.stage != "Review room" {
                    ticket.stage = "Review room".into();
                    ticket.progress = ticket.progress.max(72);
                    announce = true;
                }
                self.notice = "Split complete · both builders passed checks".into();
            }
        }
        if announce {
            self.record_activity("SPLIT", "Both isolated builders passed their checks");
        }
    }

    fn verify_builder(
        &mut self,
        index: usize,
        _: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(builder) = self.builders.get(index) else {
            return;
        };
        let name = builder.name.clone();
        let path = PathBuf::from(&builder.path);
        if !path.is_dir() {
            if let Some(builder) = self.builders.get_mut(index) {
                builder.check_status = "FAILED · path missing".into();
            }
            self.notice = format!("{name} workspace is missing");
            self.record_activity("ENFORCE", format!("{name} workspace path is missing"));
            self.save();
            cx.notify();
            return;
        }

        self.notice = format!("Checking {name} · cargo +nightly check in progress");
        if let Some(builder) = self.builders.get_mut(index) {
            builder.check_status = "RUNNING".into();
        }
        cx.notify();

        let result = Command::new("cargo")
            .args(["+nightly", "check", "--quiet"])
            .current_dir(&path)
            .output();
        match result {
            Ok(output) if output.status.success() => {
                if let Some(builder) = self.builders.get_mut(index) {
                    builder.check_status = "GREEN · cargo check".into();
                }
                self.notice = format!("{name} checks green");
                self.record_activity("ENFORCE", format!("{name} passed cargo +nightly check"));
            }
            Ok(output) => {
                let detail = String::from_utf8_lossy(&output.stderr)
                    .trim()
                    .chars()
                    .take(180)
                    .collect::<String>();
                if let Some(builder) = self.builders.get_mut(index) {
                    builder.check_status = "FAILED · cargo check".into();
                }
                self.notice = format!("{name} checks failed");
                self.record_activity(
                    "ENFORCE",
                    if detail.is_empty() {
                        format!("{name} cargo check failed")
                    } else {
                        format!("{name} cargo check failed: {detail}")
                    },
                );
            }
            Err(error) => {
                if let Some(builder) = self.builders.get_mut(index) {
                    builder.check_status = "FAILED · cargo unavailable".into();
                }
                self.notice = format!("Could not start cargo for {name}");
                self.record_activity(
                    "ENFORCE",
                    format!("Could not start cargo for {name}: {error}"),
                );
            }
        }

        self.finish_split_if_ready();
        self.save();
        cx.notify();
    }

    fn create_builders(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let workspace = PathBuf::from(&self.workspace);
        let Some(parent) = workspace.parent() else {
            self.notice = "Could not determine a parent directory for builder workspaces".into();
            self.record_activity("SPLIT", "Builder workspace parent directory is unavailable");
            self.save();
            cx.notify();
            return;
        };
        let project_name = workspace
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("project");
        let builder_root = parent.join(format!("{project_name}.forgeflow-builders"));
        if let Err(error) = fs::create_dir_all(&builder_root) {
            self.notice = "Could not create builder workspace directory".into();
            self.record_activity("SPLIT", format!("Could not create builder root: {error}"));
            self.save();
            cx.notify();
            return;
        }

        let mut builders = Vec::new();
        let mut ready = 0;
        for name in ["builder-a", "builder-b"] {
            let path = builder_root.join(name);
            let path_string = path.display().to_string();
            if path.join(".git").exists() {
                builders.push(BuilderWorkspace {
                    name: name.into(),
                    path: path_string.clone(),
                    status: "READY · existing worktree".into(),
                    check_status: "NOT RUN".into(),
                });
                ready += 1;
                continue;
            }
            if path.exists() {
                builders.push(BuilderWorkspace {
                    name: name.into(),
                    path: path_string,
                    status: "BLOCKED · path already exists".into(),
                    check_status: "SKIPPED".into(),
                });
                self.record_activity(
                    "SPLIT",
                    format!("{name} path already exists; not overwritten"),
                );
                continue;
            }

            match Command::new("git")
                .args(["worktree", "add", "--detach"])
                .arg(&path)
                .arg("HEAD")
                .current_dir(&workspace)
                .output()
            {
                Ok(output) if output.status.success() => {
                    builders.push(BuilderWorkspace {
                        name: name.into(),
                        path: path_string.clone(),
                        status: "READY · detached HEAD".into(),
                        check_status: "NOT RUN".into(),
                    });
                    ready += 1;
                    self.record_activity("SPLIT", format!("{name} isolated workspace created"));
                }
                Ok(output) => {
                    let detail = String::from_utf8_lossy(&output.stderr)
                        .trim()
                        .chars()
                        .take(180)
                        .collect::<String>();
                    builders.push(BuilderWorkspace {
                        name: name.into(),
                        path: path_string,
                        status: "BLOCKED · git worktree failed".into(),
                        check_status: "SKIPPED".into(),
                    });
                    self.record_activity(
                        "SPLIT",
                        if detail.is_empty() {
                            format!("{name} worktree creation failed")
                        } else {
                            format!("{name} worktree failed: {detail}")
                        },
                    );
                }
                Err(error) => {
                    builders.push(BuilderWorkspace {
                        name: name.into(),
                        path: path_string,
                        status: "BLOCKED · Git unavailable".into(),
                        check_status: "SKIPPED".into(),
                    });
                    self.record_activity(
                        "SPLIT",
                        format!("Could not start git for {name}: {error}"),
                    );
                }
            }
        }

        self.builders = builders;
        self.notice = format!("Builder workspaces · {ready} / 2 ready");
        self.save();
        cx.notify();
    }

    fn load_diff(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let workspace = PathBuf::from(&self.workspace);
        let result = Command::new("git")
            .args(["diff", "--no-ext-diff", "--unified=2"])
            .current_dir(&workspace)
            .output();

        match result {
            Ok(output) if output.status.success() => {
                let diff = String::from_utf8_lossy(&output.stdout);
                let preview = if diff.trim().is_empty() {
                    "Working tree is clean. There is no unstaged diff to preview.".into()
                } else {
                    diff.chars().take(4200).collect::<String>()
                };
                let truncated = diff.chars().count() > 4200;
                self.diff_preview = if truncated {
                    format!("{preview}\n\n… diff truncated at 4200 characters")
                } else {
                    preview
                };
                self.notice = if diff.trim().is_empty() {
                    "No unstaged diff · working tree is clean".into()
                } else {
                    "Loaded unstaged diff preview".into()
                };
                self.record_activity(
                    "LAND",
                    if diff.trim().is_empty() {
                        String::from("No unstaged diff to review")
                    } else {
                        String::from("Loaded unstaged diff for land review")
                    },
                );
            }
            Ok(output) => {
                let detail = String::from_utf8_lossy(&output.stderr)
                    .trim()
                    .chars()
                    .take(180)
                    .collect::<String>();
                self.diff_preview = if detail.is_empty() {
                    "Git diff failed.".into()
                } else {
                    format!("Git diff failed: {detail}")
                };
                self.notice = "Could not load diff preview".into();
                self.record_activity("LAND", "Git diff preview failed");
            }
            Err(error) => {
                self.diff_preview = format!("Could not start git: {error}");
                self.notice = "Could not start git · install Git to load diffs".into();
                self.record_activity("LAND", format!("Could not start git: {error}"));
            }
        }

        self.save();
        cx.notify();
    }

    fn finish_enforce_if_ready(&mut self) -> bool {
        let required_ready = self
            .checks
            .iter()
            .filter(|check| check.required)
            .all(|check| {
                self.check_results
                    .iter()
                    .find(|result| result.name == check.name)
                    .is_some_and(|result| result.status == "PASSED")
            });
        if !required_ready {
            return false;
        }

        if let Some(ticket) = self.tickets.get_mut(self.selected_ticket) {
            if ticket.progress < 72 && ticket.stage != "Landed" {
                ticket.stage = "Ready to split".into();
                ticket.progress = ticket.progress.max(56);
                self.notice = "Enforce complete · required gates passed".into();
                self.record_activity("ENFORCE", "All required checks passed; ready to split");
                return true;
            }
        }
        false
    }

    fn run_checks(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.check_running {
            self.notice = "Checks already running · wait for the current gate".into();
            cx.notify();
            return;
        }
        let workspace = PathBuf::from(&self.workspace);
        if !workspace.is_dir() {
            self.notice = format!("Workspace not found · {}", self.workspace);
            self.record_activity("ENFORCE", "Cannot run checks because workspace is missing");
            self.save();
            cx.notify();
            return;
        }

        let checks = self.checks.clone();
        self.check_results = checks
            .iter()
            .map(|check| CheckResult {
                name: check.name.clone(),
                status: "QUEUED".into(),
                output: String::new(),
            })
            .collect();
        self.check_running = true;
        self.notice = format!("Running {} enforce checks in background", checks.len());
        self.record_activity("ENFORCE", format!("Queued {} enforce checks", checks.len()));

        let task = cx.spawn(async move |entity, cx| {
            let results = cx
                .background_executor()
                .spawn(async move {
                    checks
                        .into_iter()
                        .map(|check| {
                            let result = Command::new(&check.program)
                                .args(&check.args)
                                .current_dir(&workspace)
                                .output();
                            match result {
                                Ok(output) => {
                                    let mut text =
                                        String::from_utf8_lossy(&output.stdout).to_string();
                                    if !output.stderr.is_empty() {
                                        if !text.is_empty() {
                                            text.push('\n');
                                        }
                                        text.push_str(&String::from_utf8_lossy(&output.stderr));
                                    }
                                    CheckResult {
                                        name: check.name,
                                        status: if output.status.success() {
                                            "PASSED".into()
                                        } else {
                                            "FAILED".into()
                                        },
                                        output: text.trim().chars().take(1200).collect(),
                                    }
                                }
                                Err(error) => CheckResult {
                                    name: check.name,
                                    status: "ERROR".into(),
                                    output: error.to_string(),
                                },
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = entity.update(cx, |app, cx| {
                app.check_results = results;
                app.check_running = false;
                let failed = app
                    .check_results
                    .iter()
                    .filter(|item| item.status == "FAILED" || item.status == "ERROR")
                    .count();
                let required_failed =
                    app.checks
                        .iter()
                        .filter(|check| check.required)
                        .any(|check| {
                            app.check_results
                                .iter()
                                .find(|result| result.name == check.name)
                                .is_none_or(|result| {
                                    result.status == "FAILED" || result.status == "ERROR"
                                })
                        });
                let stage_completed = !required_failed && app.finish_enforce_if_ready();
                if !stage_completed {
                    app.notice = if !required_failed {
                        format!(
                            "All required checks passed · {} / {}",
                            app.check_results.len() - failed,
                            app.check_results.len()
                        )
                    } else {
                        format!("Enforce checks failed · {failed} gate(s) need attention")
                    };
                }
                app.record_activity("ENFORCE", app.notice.clone());
                app.save();
                cx.notify();
            });
        });
        self.check_task = Some(task);
        self.save();
        cx.notify();
    }

    fn cancel_checks(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.check_running {
            self.check_task = None;
            self.check_running = false;
            self.notice = "Checks cancelled · current child process may finish".into();
            self.record_activity("ENFORCE", "Check task cancelled by user");
            self.save();
            cx.notify();
        }
    }

    fn verify_workspace(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let workspace = PathBuf::from(&self.workspace);
        if !workspace.is_dir() {
            self.notice = format!("Workspace not found · {}", self.workspace);
            self.record_activity("ENFORCE", "Workspace path is not a directory");
            self.save();
            cx.notify();
            return;
        }

        self.notice = "Running cargo +nightly check · workspace gate in progress".into();
        self.record_activity("ENFORCE", "Started cargo +nightly check");
        cx.notify();

        let result = Command::new("cargo")
            .args(["+nightly", "check", "--quiet"])
            .current_dir(&workspace)
            .output();

        match result {
            Ok(output) if output.status.success() => {
                self.notice = "Workspace checks green · cargo +nightly check passed".into();
                self.record_activity("ENFORCE", "cargo +nightly check passed");
                if let Some(ticket) = self.tickets.get_mut(self.selected_ticket) {
                    if ticket.progress < 100 {
                        ticket.stage = "Verified".into();
                        ticket.progress = ticket.progress.max(88);
                    }
                }
            }
            Ok(output) => {
                let bytes: &[u8] = if output.stderr.is_empty() {
                    &output.stdout
                } else {
                    &output.stderr
                };
                let detail = String::from_utf8_lossy(bytes)
                    .lines()
                    .rev()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("cargo check failed")
                    .trim()
                    .chars()
                    .take(180)
                    .collect::<String>();
                self.notice = "Workspace checks failed · inspect the run journal".into();
                self.record_activity("ENFORCE", format!("cargo check failed: {detail}"));
                if let Some(ticket) = self.tickets.get_mut(self.selected_ticket) {
                    ticket.stage = "Needs fix".into();
                }
            }
            Err(error) => {
                self.notice = "Could not start cargo · verify the Rust toolchain".into();
                self.record_activity("ENFORCE", format!("Could not start cargo: {error}"));
            }
        }

        self.save();
        cx.notify();
    }

    fn add_ticket(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.tickets.push(Ticket {
            title: "Turn the latest annoyance into a skill edit".into(),
            meta: format!(
                "SF-{} · new intake · decision memory",
                105 + self.tickets.len()
            ),
            stage: "Decide".into(),
            progress: 8,
        });
        self.selected_ticket = self.tickets.len() - 1;
        self.notice = "New ticket added to the autonomous queue".into();
        self.record_activity("DECIDE", "New ticket added to the autonomous queue");
        self.save();
        cx.notify();
    }

    fn choose_ticket(
        &mut self,
        index: usize,
        _: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_ticket = index;
        self.notice = format!("Selected {}", self.tickets[index].title);
        self.save();
        cx.notify();
    }

    fn pill(text: impl Into<SharedString>, color: u32) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_full()
            .bg(rgb(color))
            .text_xs()
            .text_color(rgb(BG))
            .child(text.into())
    }

    fn card(title: &'static str, body: impl IntoElement) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_lg()
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_sm().text_color(rgb(TEXT)).child(title)),
            )
            .child(body)
    }

    fn stat(
        label: &'static str,
        value: &'static str,
        detail: &'static str,
        accent: u32,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .rounded_lg()
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER))
            .child(div().text_xs().text_color(rgb(MUTED)).child(label))
            .child(div().text_2xl().text_color(rgb(accent)).child(value))
            .child(div().text_xs().text_color(rgb(MUTED)).child(detail))
    }

    fn stage_card(
        number: &'static str,
        title: &'static str,
        subtitle: &'static str,
        status: &'static str,
        color: u32,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(172.))
            .p_3()
            .rounded_lg()
            .bg(rgb(PANEL_ALT))
            .border_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(MUTED)).child(number))
                    .child(Self::pill(status, color)),
            )
            .child(div().text_sm().text_color(rgb(TEXT)).child(title))
            .child(div().text_xs().text_color(rgb(MUTED)).child(subtitle))
    }

    fn overview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self
            .selected_ticket
            .min(self.tickets.len().saturating_sub(1));

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .text_color(rgb(TEXT))
                            .child("Ship while you sleep."),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(MUTED))
                            .child("A decision-first control plane for autonomous teams."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(CYAN))
                            .text_sm()
                            .text_color(rgb(BG))
                            .cursor_pointer()
                            .on_mouse_up(MouseButton::Left, cx.listener(Self::run_factory))
                            .child("Run factory"),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(0x19302f))
                            .border_1()
                            .border_color(rgb(0x2c6d62))
                            .text_sm()
                            .text_color(rgb(CYAN))
                            .cursor_pointer()
                            .on_mouse_up(MouseButton::Left, cx.listener(Self::verify_workspace))
                            .child("Verify workspace"),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(PANEL_ALT))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .text_sm()
                            .text_color(rgb(TEXT))
                            .cursor_pointer()
                            .on_mouse_up(MouseButton::Left, cx.listener(Self::add_ticket))
                            .child("+ New ticket"),
                    ),
            );

        let stats = div()
            .flex()
            .gap_3()
            .child(Self::stat("ACTIVE TICKETS", "04", "+2 this week", CYAN))
            .child(Self::stat("CHECKS GREEN", "92%", "14 / 15 enforced", CYAN))
            .child(Self::stat("MEDIAN RUN", "2:38", "−17m vs baseline", AMBER))
            .child(Self::stat("ROLLBACKS", "03", "0 in last 24h", RED));

        let pipeline = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("FACTORY PIPELINE"),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(Self::stage_card(
                        "01",
                        "Decide",
                        "memory before prompts",
                        "READY",
                        CYAN,
                    ))
                    .child(Self::stage_card(
                        "02",
                        "Enforce",
                        "rules become checks",
                        "14 / 15",
                        CYAN,
                    ))
                    .child(Self::stage_card(
                        "03",
                        "Split",
                        "blind builders + review",
                        "2 ROUNDS",
                        AMBER,
                    ))
                    .child(Self::stage_card(
                        "04",
                        "Land",
                        "one writer to main",
                        "GATED",
                        CYAN,
                    ))
                    .child(Self::stage_card(
                        "05",
                        "Improve",
                        "A/B the annoyance",
                        "QUEUED",
                        AMBER,
                    )),
            );

        let queue =
            div()
                .flex()
                .flex_col()
                .gap_3()
                .w(px(610.))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child("AUTONOMOUS QUEUE"),
                )
                .child(div().flex().flex_col().gap_2().children(
                    self.tickets.iter().enumerate().map(|(index, ticket)| {
                        let is_selected = index == selected;
                        let accent = if is_selected { CYAN } else { BORDER };
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_3()
                            .rounded_lg()
                            .bg(rgb(if is_selected { 0x18242b } else { PANEL }))
                            .border_1()
                            .border_color(rgb(accent))
                            .cursor_pointer()
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(move |app, event: &MouseUpEvent, window, cx| {
                                    app.choose_ticket(index, event, window, cx)
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(TEXT))
                                            .child(ticket.title.clone()),
                                    )
                                    .child(Self::pill(
                                        ticket.stage.clone(),
                                        if ticket.stage == "Landed" {
                                            CYAN
                                        } else {
                                            AMBER
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(MUTED))
                                            .child(ticket.meta.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(MUTED))
                                            .child(format!("{}%", ticket.progress)),
                                    ),
                            )
                    }),
                ));

        let memory = Self::card(
            "DECISION MEMORY",
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().flex().items_center().justify_between().child(div().text_sm().text_color(rgb(TEXT)).child("Three short files · one source of truth")).child(Self::pill("SYNCED", CYAN)))
                .child(div().text_xs().text_color(rgb(MUTED)).child("Agents read these before they ask. New decisions become durable, searchable memory.")),
        );

        let queue_and_memory = div().flex().gap_4().child(queue).child(memory);
        let checks_card = Self::card(
            "ENFORCE GATES",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(self.check_results.iter().map(|result| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(rgb(TEXT))
                                        .child(result.name.clone()),
                                )
                                .child(Self::pill(
                                    result.status.clone(),
                                    if result.status == "PASSED" {
                                        CYAN
                                    } else if result.status == "FAILED" || result.status == "ERROR"
                                    {
                                        RED
                                    } else {
                                        AMBER
                                    },
                                )),
                        )
                        .child(div().text_xs().text_color(rgb(MUTED)).child(
                            if result.output.is_empty() {
                                "No output".to_string()
                            } else {
                                result.output.chars().take(240).collect::<String>()
                            },
                        ))
                }))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(CYAN))
                                .text_xs()
                                .text_color(rgb(BG))
                                .cursor_pointer()
                                .on_mouse_up(MouseButton::Left, cx.listener(Self::run_checks))
                                .child(if self.check_running {
                                    "Checks running…"
                                } else {
                                    "Run enforce checks"
                                }),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(PANEL_ALT))
                                .border_1()
                                .border_color(rgb(BORDER))
                                .text_xs()
                                .text_color(rgb(TEXT))
                                .cursor_pointer()
                                .on_mouse_up(MouseButton::Left, cx.listener(Self::cancel_checks))
                                .child("Cancel"),
                        ),
                ),
        );
        let workspace_card =
            Self::card(
                "WORKSPACE GATE",
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT))
                            .child(self.workspace.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(rgb(MUTED)).child(
                                "cargo +nightly check · local execution · no cloud required",
                            ))
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(if self.git_clean { 0x19302f } else { 0x3a2b1d }))
                                    .text_xs()
                                    .text_color(rgb(if self.git_clean { CYAN } else { AMBER }))
                                    .cursor_pointer()
                                    .on_mouse_up(MouseButton::Left, cx.listener(Self::refresh_git))
                                    .child(format!(
                                        "{} · {}",
                                        self.git_branch,
                                        if self.git_clean {
                                            "CLEAN".to_string()
                                        } else {
                                            format!("{} CHANGED", self.git_changes)
                                        }
                                    )),
                            ),
                    ),
            );
        let diff_card = Self::card(
            "DIFF PREVIEW",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(BG))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(self.diff_preview.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(
                            if self.builders.len() >= 2
                                && self.builders.iter().all(|builder| {
                                    builder.status.starts_with("READY")
                                        && builder.check_status.starts_with("GREEN")
                                })
                            {
                                CYAN
                            } else {
                                MUTED
                            },
                        ))
                        .child(
                            if self.builders.len() >= 2
                                && self.builders.iter().all(|builder| {
                                    builder.status.starts_with("READY")
                                        && builder.check_status.starts_with("GREEN")
                                })
                            {
                                "SPLIT COMPLETE · 2 / 2 BUILDERS GREEN"
                            } else {
                                "SPLIT READY WHEN BOTH BUILDERS PASS"
                            },
                        ),
                )
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(rgb(PANEL_ALT))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .text_xs()
                        .text_color(rgb(TEXT))
                        .cursor_pointer()
                        .on_mouse_up(MouseButton::Left, cx.listener(Self::load_diff))
                        .child("Load unstaged diff"),
                ),
        );
        let builders_card = Self::card(
            "BUILDER WORKSPACES",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(if self.builders.is_empty() {
                    vec![div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child("No isolated builder workspaces created yet.")
                        .into_any_element()]
                } else {
                    self.builders
                        .iter()
                        .map(|builder| {
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(TEXT))
                                                .child(builder.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(MUTED))
                                                .child(builder.path.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .items_end()
                                        .gap_1()
                                        .child(Self::pill(
                                            builder.status.clone(),
                                            if builder.status.starts_with("READY") {
                                                CYAN
                                            } else {
                                                AMBER
                                            },
                                        ))
                                        .child(
                                            div()
                                                .px_2()
                                                .py_1()
                                                .rounded_md()
                                                .bg(rgb(PANEL_ALT))
                                                .border_1()
                                                .border_color(rgb(BORDER))
                                                .text_xs()
                                                .text_color(rgb(TEXT))
                                                .cursor_pointer()
                                                .on_mouse_up(
                                                    MouseButton::Left,
                                                    cx.listener({
                                                        let index = self
                                                            .builders
                                                            .iter()
                                                            .position(|item| item.name == builder.name)
                                                            .unwrap_or(0);
                                                        move |app, event: &MouseUpEvent, window, cx| {
                                                            app.verify_builder(index, event, window, cx)
                                                        }
                                                    }),
                                                )
                                                .child(builder.check_status.clone()),
                                        ),
                                )
                                .into_any_element()
                        })
                        .collect::<Vec<_>>()
                })
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(rgb(PANEL_ALT))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .text_xs()
                        .text_color(rgb(TEXT))
                        .cursor_pointer()
                        .on_mouse_up(MouseButton::Left, cx.listener(Self::create_builders))
                        .child("Create / refresh builder workspaces"),
                ),
        );
        let journal = Self::card(
            "RUN JOURNAL",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(self.activity.iter().rev().take(5).map(|entry| {
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(Self::pill(entry.stage.clone(), CYAN))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(entry.message.clone()),
                        )
                })),
        );
        let notice = div()
            .p_3()
            .rounded_lg()
            .bg(rgb(0x10221f))
            .border_1()
            .border_color(rgb(0x2c6d62))
            .text_sm()
            .text_color(rgb(CYAN))
            .child(self.notice.clone());

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(header)
            .child(stats)
            .child(pipeline)
            .child(queue_and_memory)
            .child(checks_card)
            .child(workspace_card)
            .child(diff_card)
            .child(builders_card)
            .child(journal)
            .child(notice)
    }

    fn section_view(
        &self,
        title: &'static str,
        subtitle: &'static str,
        cards: Vec<(&'static str, &'static str, &'static str)>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_2xl().text_color(rgb(TEXT)).child(title))
                    .child(div().text_sm().text_color(rgb(MUTED)).child(subtitle)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(cards.into_iter().map(|(label, body, status)| {
                        Self::card(
                            label,
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(div().text_sm().text_color(rgb(TEXT)).child(body))
                                .child(Self::pill(status, CYAN)),
                        )
                    })),
            )
    }
}

impl Render for SoftwareFactoryApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let section = self.section;
        let content = match section {
            Section::Overview => self.overview(cx).into_any_element(),
            Section::Decide => self
                .section_view(
                    "Decide",
                    "Make the decision once. Store the reasoning where every agent can read it.",
                    vec![
                        (
                            "/design-principles",
                            "Tradeoffs, defaults, and things that must never happen.",
                            "12 RULES",
                        ),
                        (
                            "/project-goals",
                            "Priorities translated into measurable outcomes.",
                            "4 METRICS",
                        ),
                        (
                            "/empirical-research",
                            "Experiments that answer a question before code is written.",
                            "3 ACTIVE",
                        ),
                    ],
                )
                .into_any_element(),
            Section::Enforce => self
                .section_view(
                    "Enforce",
                    "Delete prose when a type, lint, test, or mutation check can enforce it.",
                    vec![
                        (
                            "Lint contract",
                            "15 rules checked in code; 1 rule needs a new assertion.",
                            "14 / 15",
                        ),
                        (
                            "Mutation lab",
                            "Five planted bugs replayed against the current test suite.",
                            "4 CAUGHT",
                        ),
                        (
                            "Cross-platform gate",
                            "The same commit is checked on Windows, macOS, and Linux.",
                            "GREEN",
                        ),
                    ],
                )
                .into_any_element(),
            Section::Split => self
                .section_view(
                    "Split",
                    "Independent builders. Anonymous reviewers. Reproducible bugs only.",
                    vec![
                        (
                            "Builder A",
                            "Isolated workspace · implementation path 1.",
                            "READY",
                        ),
                        (
                            "Builder B",
                            "Isolated workspace · implementation path 2.",
                            "READY",
                        ),
                        (
                            "Blind reviewers",
                            "Two different model profiles, two rounds maximum.",
                            "WAITING",
                        ),
                    ],
                )
                .into_any_element(),
            Section::Land => self
                .section_view(
                    "Land",
                    "One writer to main. Batch no larger than three changes.",
                    vec![
                        (
                            "Merge queue",
                            "SF-104 is next; the queue is ordered by verification evidence.",
                            "1 NEXT",
                        ),
                        (
                            "Bisect",
                            "If a gate fails, split the batch and return only the bad change.",
                            "ARMED",
                        ),
                        (
                            "Platform gates",
                            "Linux, macOS, and Windows checks must all be green.",
                            "3 / 3",
                        ),
                    ],
                )
                .into_any_element(),
            Section::Improve => self
                .section_view(
                    "Improve",
                    "Turn an annoyance into a skill edit, then keep it only if it wins.",
                    vec![
                        (
                            "Experiment 07",
                            "Concise agent brief vs. current brief on the same task set.",
                            "RUNNING",
                        ),
                        (
                            "Blind judge",
                            "The judge does not know which version produced the result.",
                            "HIDDEN",
                        ),
                        (
                            "Memory writeback",
                            "Winning edits become durable skills; neutral edits are deleted.",
                            "AUTO",
                        ),
                    ],
                )
                .into_any_element(),
        };

        let nav = |label: &'static str,
                   selected: bool,
                   handler: fn(
            &mut SoftwareFactoryApp,
            &MouseUpEvent,
            &mut Window,
            &mut Context<SoftwareFactoryApp>,
        )| {
            div()
                .w_full()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(rgb(if selected { 0x1b2f35 } else { BG }))
                .text_color(rgb(if selected { CYAN } else { MUTED }))
                .text_sm()
                .cursor_pointer()
                .on_mouse_up(MouseButton::Left, cx.listener(handler))
                .child(label)
        };

        let brand = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .size_8()
                    .rounded_md()
                    .bg(rgb(CYAN))
                    .text_color(rgb(BG))
                    .text_lg()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child("F"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().text_color(rgb(TEXT)).child("FORGEFLOW"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child("software factory"),
                    ),
            );

        let sidebar = div()
            .flex()
            .flex_col()
            .w(px(224.))
            .p_4()
            .gap_4()
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(brand)
            .child(div().flex().flex_col().gap_1().children(vec![
                nav(
                    "Overview",
                    section == Section::Overview,
                    SoftwareFactoryApp::select_overview,
                ),
                nav(
                    "01  Decide",
                    section == Section::Decide,
                    SoftwareFactoryApp::select_decide,
                ),
                nav(
                    "02  Enforce",
                    section == Section::Enforce,
                    SoftwareFactoryApp::select_enforce,
                ),
                nav(
                    "03  Split",
                    section == Section::Split,
                    SoftwareFactoryApp::select_split,
                ),
                nav(
                    "04  Land",
                    section == Section::Land,
                    SoftwareFactoryApp::select_land,
                ),
                nav(
                    "05  Improve",
                    section == Section::Improve,
                    SoftwareFactoryApp::select_improve,
                ),
            ]))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .mt_auto()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(PANEL))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .child(div().text_xs().text_color(rgb(MUTED)).child("SOURCE POST"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT))
                            .child("@0xCodez · captured locally"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child("8 slide images · Rust + GPUI"),
                    ),
            );

        let topbar = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size_2().rounded_full().bg(rgb(CYAN)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child("FACTORY / CONTROL PLANE"),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("LOCAL MODE · NO CLOUD REQUIRED"),
            );

        div()
            .flex()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .child(sidebar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap_4()
                    .p_6()
                    .child(topbar)
                    .child(content),
            )
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1440.), px(940.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| SoftwareFactoryApp::load()),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::{BuilderWorkspace, CheckResult, SoftwareFactoryApp};

    fn builder(name: &str, check_status: &str) -> BuilderWorkspace {
        BuilderWorkspace {
            name: name.into(),
            path: format!("C:/forgeflow/{name}"),
            status: "READY · detached HEAD".into(),
            check_status: check_status.into(),
        }
    }

    #[test]
    fn enforce_completes_when_required_checks_pass() {
        let mut app = SoftwareFactoryApp::defaults();
        app.tickets[0].stage = "Enforce".into();
        app.tickets[0].progress = 48;
        app.check_results = vec![
            CheckResult {
                name: "cargo check".into(),
                status: "PASSED".into(),
                output: String::new(),
            },
            CheckResult {
                name: "cargo test".into(),
                status: "PASSED".into(),
                output: String::new(),
            },
            CheckResult {
                name: "cargo fmt".into(),
                status: "FAILED".into(),
                output: "formatting needed".into(),
            },
        ];

        assert!(app.finish_enforce_if_ready());
        assert_eq!(app.tickets[0].stage, "Ready to split");
        assert_eq!(app.tickets[0].progress, 56);
    }

    #[test]
    fn enforce_stays_open_when_required_check_fails() {
        let mut app = SoftwareFactoryApp::defaults();
        app.tickets[0].stage = "Enforce".into();
        app.tickets[0].progress = 48;
        app.check_results[0].status = "FAILED".into();
        app.check_results[1].status = "PASSED".into();

        assert!(!app.finish_enforce_if_ready());
        assert_eq!(app.tickets[0].stage, "Enforce");
    }

    #[test]
    fn split_completes_when_both_builders_are_green() {
        let mut app = SoftwareFactoryApp::defaults();
        app.builders = vec![
            builder("builder-a", "GREEN · cargo check"),
            builder("builder-b", "GREEN · cargo check"),
        ];

        app.finish_split_if_ready();

        assert_eq!(app.tickets[0].stage, "Review room");
        assert_eq!(app.tickets[0].progress, 72);
        assert_eq!(app.notice, "Split complete · both builders passed checks");
    }

    #[test]
    fn split_stays_open_until_every_builder_is_green() {
        let mut app = SoftwareFactoryApp::defaults();
        app.builders = vec![
            builder("builder-a", "GREEN · cargo check"),
            builder("builder-b", "FAILED · cargo check"),
        ];

        app.finish_split_if_ready();

        assert_eq!(app.tickets[0].stage, "Review room");
        assert_eq!(app.tickets[0].progress, 72);
        assert_ne!(app.notice, "Split complete · both builders passed checks");
    }
}
