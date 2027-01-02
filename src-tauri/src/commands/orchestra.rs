//! Agent chains (Phase 11b): planner → workers → optional reviewer.
//!
//! One launch runs the whole chain on the picked provider: a planner turn
//! reads the workspace and assigns workers through `assign_worker`; each
//! assignment becomes a worker turn (a child of the chain task) that does
//! the work and reports through `report_result`; an optional reviewer turn
//! reviews the combined worktree diff afterwards. Every child turn rides
//! `runner::start_turn` — governor, approval parking, cancellation and the
//! registry are the turn machinery's, not a second implementation.
//!
//! Stop semantics: the chain task has no join handle of its own (like the
//! audit parent) — `agent_stop_task` parks it Stopped and cascades to the
//! live children, and the engine checks the chain's status before every
//! spawn and on every poll, so a stop is never missed and never re-spawns.

use std::time::{Duration, Instant};

use tauri::{AppHandle, State};

use crate::commands::agents::{AgentState, AgentTask, TaskStatus, WorkerAssignment, now_ms};
use crate::commands::runner::{ChatState, TurnRequest, cancel_turn, start_turn};
use crate::providers::{ChatMessage, ProviderConfig, ToolSpec};

/// Hard cap on the workers one planner may assign: past this the chain is
/// no longer a chain but a queue, and every snapshot carries the list.
pub const MAX_CHAIN_WORKERS: usize = 8;
/// The goal text the launch form accepts.
const MAX_GOAL_CHARS: usize = 4000;
/// One assignment's title / instructions.
const MAX_TITLE_CHARS: usize = 120;
const MAX_INSTRUCTIONS_CHARS: usize = 4000;
/// One worker's `report_result` summary.
const MAX_SUMMARY_CHARS: usize = 4000;
/// The chain task's own result summary (workers' summaries concatenated).
const MAX_CHAIN_RESULT_CHARS: usize = 16_000;
/// Poll spacing while waiting for a child turn.
const CHILD_POLL: Duration = Duration::from_millis(500);
/// Per-child wait cap: a turn's own stream timeouts bound a stuck model,
/// but the tool loop's auto-continue can legitimately run long — past this
/// the child is cancelled and the chain moves on (planner: the chain ends).
const CHILD_WAIT_CAP: Duration = Duration::from_secs(2 * 60 * 60);

pub const ASSIGN_WORKER_TOOL: &str = "assign_worker";
pub const REPORT_RESULT_TOOL: &str = "report_result";

/// What the planner turn is told (system section): its role and the rules
/// that make the assignments usable by workers that run alone.
pub(crate) const PLANNER_NOTE: &str = "You are the planner of an agent chain. Look at the workspace with the tools you have (reading, searching, the web), then split the goal into worker assignments with the assign_worker tool: one call per worker, each with a title and the instructions that worker needs. Workers run in parallel after you finish; they cannot talk to each other, to you, or to the user, and they cannot ask questions. Every assignment must therefore be complete on its own: what to build or change, which files it owns (parallel workers may touch other files), and how to check its result. Do not do the work yourself beyond reading — you have no write or command tools. Assign as many workers as the goal needs (at most 8), or none at all when the goal needs no work.";

/// What a worker turn is told (system section).
pub(crate) const WORKER_NOTE: &str = "You are one worker of an agent chain. Other workers run in parallel on the same workspace — stay inside the files your assignment names and do not undo another worker's changes. When the work is done and verified, call report_result with a short summary of what you changed and how you verified it; that summary is the chain's record of your work and the user reads it.";

/// The tools a chain planner keeps: the looking tools plus the assignment
/// tool. Everything that changes the workspace (and every MCP tool, whose
/// effects nobody here knows) is neither offered nor run.
pub fn planner_allows(tool: &str) -> bool {
    matches!(
        tool,
        "read_file" | "list_dir" | "search" | "web_search" | "web_fetch" | ASSIGN_WORKER_TOOL
    )
}

/// The tools a chain worker keeps: the working set (files, search, web,
/// commands — every effect goes through the normal approval machinery)
/// plus its report. No browser, no media generation, no MCP in this phase.
pub fn worker_allows(tool: &str) -> bool {
    matches!(
        tool,
        "read_file"
            | "write_file"
            | "edit_file"
            | "list_dir"
            | "search"
            | "web_search"
            | "web_fetch"
            | "run_command"
            | "command_output"
            | "stop_command"
            | REPORT_RESULT_TOOL
    )
}

/// The `assign_worker` tool spec: the schema IS the validation, like
/// `report_finding` — a call that does not fit comes back to the model as
/// a tool error it can fix.
pub fn assign_worker_spec() -> ToolSpec {
    ToolSpec {
        name: ASSIGN_WORKER_TOOL.to_string(),
        description: format!(
            "Assign one worker of the agent chain. The worker runs after you finish, alone, \
             in the same workspace: it cannot ask questions or see this conversation. Give it \
             everything it needs in the instructions: what to build or change, which files it \
             owns (other workers run in parallel and may touch other files), and how to check \
             its result. At most {MAX_CHAIN_WORKERS} workers per chain."
        ),
        input_schema: serde_json::json!({
            "type": "object",
            "properties": {
                "title": {
                    "type": "string",
                    "description": "Short name for the worker (max 120 characters)"
                },
                "instructions": {
                    "type": "string",
                    "description": "Everything the worker needs: the task, the files it owns, how to verify the result (max 4000 characters)"
                }
            },
            "required": ["title", "instructions"]
        }),
    }
}

/// The `report_result` tool spec: the worker's single structured report.
pub fn report_result_spec() -> ToolSpec {
    ToolSpec {
        name: REPORT_RESULT_TOOL.to_string(),
        description: format!(
            "Report your finished work to the chain. The summary is recorded on the chain's \
             task and read by the user — say what you changed and how you verified it \
             (max {MAX_SUMMARY_CHARS} characters). The first report is the one that counts."
        ),
        input_schema: serde_json::json!({
            "type": "object",
            "properties": {
                "summary": {
                    "type": "string",
                    "description": "What was changed and how it was verified"
                }
            },
            "required": ["summary"]
        }),
    }
}

/// Validates one `assign_worker` call against the caps and the current
/// worker count; the error goes back to the model as the tool result.
pub(crate) fn parse_assign_worker(
    arguments: &str,
    current: usize,
) -> Result<WorkerAssignment, String> {
    if current >= MAX_CHAIN_WORKERS {
        return Err(format!(
            "the chain already has {MAX_CHAIN_WORKERS} workers — finish the goal with the \
             workers you have, or drop one assignment and re-issue"
        ));
    }
    #[derive(serde::Deserialize)]
    struct Args {
        title: String,
        instructions: String,
    }
    let args: Args = serde_json::from_str(arguments).map_err(|e| {
        format!(
            "invalid assign_worker arguments: {e} — pass a JSON object with title and instructions"
        )
    })?;
    let title = args.title.trim();
    let instructions = args.instructions.trim();
    if title.is_empty() || instructions.is_empty() {
        return Err("title and instructions must not be empty".to_string());
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(format!(
            "the title is longer than {MAX_TITLE_CHARS} characters"
        ));
    }
    if instructions.chars().count() > MAX_INSTRUCTIONS_CHARS {
        return Err(format!(
            "the instructions are longer than {MAX_INSTRUCTIONS_CHARS} characters"
        ));
    }
    Ok(WorkerAssignment {
        title: title.to_string(),
        instructions: instructions.to_string(),
    })
}

/// Validates one `report_result` call against the caps.
pub(crate) fn parse_report_result(arguments: &str) -> Result<String, String> {
    #[derive(serde::Deserialize)]
    struct Args {
        summary: String,
    }
    let args: Args = serde_json::from_str(arguments).map_err(|e| {
        format!("invalid report_result arguments: {e} — pass a JSON object with summary")
    })?;
    let summary = args.summary.trim();
    if summary.is_empty() {
        return Err("the summary must not be empty".to_string());
    }
    if summary.chars().count() > MAX_SUMMARY_CHARS {
        return Err(format!(
            "the summary is longer than {MAX_SUMMARY_CHARS} characters"
        ));
    }
    Ok(summary.to_string())
}

/// The planner's first message: the goal and the workspace, nothing else —
/// the role rules travel in the system section.
fn planner_message(goal: &str, root: &str) -> String {
    format!("Goal:\n{goal}\n\nWorkspace: {root}")
}

/// One worker's first message: the chain goal for context, then its own
/// assignment in full (the worker sees nothing else).
fn worker_message(goal: &str, assign: &WorkerAssignment) -> String {
    format!(
        "Chain goal (context only — your assignment below is what you do):\n{goal}\n\n\
         Your assignment — {}:\n{}\n\n\
         Do the work now. When it is done and verified, call report_result with your summary.",
        assign.title, assign.instructions
    )
}

fn user_message(content: String) -> ChatMessage {
    ChatMessage {
        role: "user".to_string(),
        content,
        tool_calls: None,
        tool_call_id: None,
        attachments: None,
    }
}

/// How a wait for one child turn ended.
enum WaitEnd {
    /// The child reached a terminal status.
    Terminal(TaskStatus),
    /// The chain task was stopped underneath us.
    ChainStopped,
    /// The per-child cap expired; the caller cancels the child.
    Cap,
}

/// Polls one child turn to a terminal status, watching the chain's own
/// status so a user stop ends the wait immediately.
async fn wait_child(agents: &AgentState, chain: &str, child: &str) -> WaitEnd {
    let start = Instant::now();
    loop {
        if agents.get(chain).map(|t| t.status) == Some(TaskStatus::Stopped) {
            return WaitEnd::ChainStopped;
        }
        if let Some(t) = agents.get(child) {
            match t.status {
                TaskStatus::Done | TaskStatus::Failed | TaskStatus::Stopped => {
                    return WaitEnd::Terminal(t.status);
                }
                _ => {}
            }
        }
        if start.elapsed() > CHILD_WAIT_CAP {
            return WaitEnd::Cap;
        }
        tokio::time::sleep(CHILD_POLL).await;
    }
}

/// The chain's end state: what the chain task closes as.
enum ChainEnd {
    Done {
        detail: String,
        result: Option<String>,
    },
    Failed(String),
    Stopped,
}

/// Starts one agent chain: registers the chain task, then runs the whole
/// chain on a spawned task (the IPC returns at once). Every child turn is
/// a normal turn on the picked provider with the chain as its parent.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn orchestra_start(
    app: tauri::AppHandle,
    chat: State<'_, ChatState>,
    agents: State<'_, AgentState>,
    channel: String,
    workspace_root: String,
    goal: String,
    config: ProviderConfig,
    conversation: Option<String>,
    reviewer_workflow: Option<String>,
) -> Result<(), String> {
    let goal = goal.trim().to_string();
    if goal.is_empty() {
        return Err("a chain needs a goal".to_string());
    }
    if goal.chars().count() > MAX_GOAL_CHARS {
        return Err(format!(
            "the goal is longer than {MAX_GOAL_CHARS} characters"
        ));
    }
    let root = workspace_root.trim().to_string();
    if root.is_empty() {
        return Err("a chain needs a workspace".to_string());
    }
    if channel.trim().is_empty() {
        return Err("missing channel".to_string());
    }
    // The reviewer is validated up front: an unknown id must fail the
    // launch, not surface mid-chain.
    let reviewer = match reviewer_workflow.as_deref() {
        None | Some("") => None,
        Some(id) => {
            let found = crate::commands::workflows::review_workflows()
                .iter()
                .find(|w| w.id == id)
                .map(|w| w.id)
                .ok_or("unknown reviewer workflow")?;
            Some(found)
        }
    };

    let agents = agents.inner().clone();
    let chat_state = chat.inner().clone();
    agents.register(
        &app,
        AgentTask {
            id: channel.clone(),
            parent: None,
            conversation: conversation.clone(),
            kind: "chain".into(),
            label: "Agent chain".into(),
            status: TaskStatus::Running,
            detail: "planning".to_string(),
            cancel_channel: Some(channel.clone()),
            started_ms: now_ms(),
            tools: Vec::new(),
            findings: Vec::new(),
            audit_stages: Vec::new(),
            assignments: Vec::new(),
            result: None,
        },
    );

    let app_for_engine = app.clone();
    let app_for_close = app.clone();
    let agents_for_engine = agents.clone();
    // The chain id outlives the move into the engine: the close below
    // writes the final status under it.
    let end_channel = channel.clone();
    tokio::spawn(async move {
        let end = run_chain(
            app_for_engine,
            chat_state,
            agents_for_engine,
            channel,
            root,
            goal,
            config,
            conversation,
            reviewer,
        )
        .await;
        match end {
            ChainEnd::Done { detail, result } => agents.update(&app_for_close, &end_channel, |t| {
                t.status = TaskStatus::Done;
                t.detail = detail;
                t.result = result;
            }),
            ChainEnd::Failed(why) => agents.update(&app_for_close, &end_channel, |t| {
                t.status = TaskStatus::Failed;
                t.detail = why;
            }),
            ChainEnd::Stopped => agents.update(&app_for_close, &end_channel, |t| {
                // A stop parks the task before the engine notices (no join
                // handle); anything else writing here is a late close the
                // status guard refuses anyway — but keep the detail honest.
                if t.status != TaskStatus::Stopped {
                    t.status = TaskStatus::Stopped;
                }
                if t.detail.is_empty() {
                    t.detail = "stopped by the user".to_string();
                }
            }),
        }
    });
    Ok(())
}

/// The chain body: planner → workers → optional reviewer. `channel` is
/// moved in as the chain task id; the end state comes back for the caller
/// to close the task with.
#[allow(clippy::too_many_arguments)]
async fn run_chain(
    app: AppHandle,
    chat: ChatState,
    agents: AgentState,
    channel: String,
    root: String,
    goal: String,
    config: ProviderConfig,
    conversation: Option<String>,
    reviewer: Option<&'static str>,
) -> ChainEnd {
    // The "always allow" set and the approval grouping key: the launching
    // conversation when there is one, else the chain itself.
    let scope = conversation.clone().unwrap_or_else(|| channel.clone());
    let end_channel = channel;

    // ---- Planner -------------------------------------------------------
    let planner_channel = format!("{end_channel}/planner");
    if let Err(e) = start_turn(
        app.clone(),
        &chat,
        agents.clone(),
        planner_channel.clone(),
        TurnRequest {
            config: config.clone(),
            messages: vec![user_message(planner_message(&goal, &root))],
            rules: None,
            skill_names: None,
            workspace_root: Some(root.clone()),
            web_tools: Some(true),
            exec_tools: Some(false),
            exec_scope: Some(scope.clone()),
            auto_approve: false,
            command_auto: false,
            command_confined: false,
            kind: "plan".into(),
            label: "planner".into(),
            report_finding: false,
            local_tools: None,
            ui_language: None,
            answer_symbols: false,
            ssh_targets: false,
            plan_mode: false,
            parent: Some(end_channel.clone()),
        },
    ) {
        return ChainEnd::Failed(format!("could not start the planner: {e}"));
    }
    let planner_status = match wait_child(&agents, &end_channel, &planner_channel).await {
        WaitEnd::ChainStopped => {
            cancel_turn(&app, &chat, &agents, &planner_channel).ok();
            return ChainEnd::Stopped;
        }
        WaitEnd::Cap => {
            cancel_turn(&app, &chat, &agents, &planner_channel).ok();
            return ChainEnd::Failed("the planner ran past the wait cap".to_string());
        }
        WaitEnd::Terminal(s) => s,
    };
    match planner_status {
        TaskStatus::Done => {}
        TaskStatus::Failed => {
            let detail = agents
                .get(&planner_channel)
                .map(|t| t.detail)
                .unwrap_or_else(|| "no detail".to_string());
            return ChainEnd::Failed(format!("the planner failed: {detail}"));
        }
        // The user stopped the planner: the chain has no plan, it ends.
        _ => return ChainEnd::Stopped,
    }
    let assignments = agents
        .get(&planner_channel)
        .map(|t| t.assignments.clone())
        .unwrap_or_default();
    if assignments.is_empty() {
        return ChainEnd::Done {
            detail: "the planner assigned no workers".to_string(),
            result: None,
        };
    }

    // ---- Workers -------------------------------------------------------
    // Stop check before EVERY spawn: a stop landing while the planner was
    // finishing must not queue workers behind it.
    let mut workers: Vec<(String, WorkerAssignment)> = Vec::new();
    for (i, assign) in assignments.iter().take(MAX_CHAIN_WORKERS).enumerate() {
        if is_stopped(&agents, &end_channel) {
            return ChainEnd::Stopped;
        }
        let wchan = format!("{end_channel}/worker/{}", i + 1);
        if let Err(e) = start_turn(
            app.clone(),
            &chat,
            agents.clone(),
            wchan.clone(),
            TurnRequest {
                config: config.clone(),
                messages: vec![user_message(worker_message(&goal, assign))],
                rules: None,
                skill_names: None,
                workspace_root: Some(root.clone()),
                web_tools: Some(true),
                exec_tools: Some(true),
                exec_scope: Some(scope.clone()),
                auto_approve: false,
                command_auto: false,
                command_confined: false,
                kind: "worker".into(),
                label: assign.title.clone(),
                report_finding: false,
                local_tools: None,
                ui_language: None,
                answer_symbols: false,
                ssh_targets: false,
                plan_mode: false,
                parent: Some(end_channel.clone()),
            },
        ) {
            // One worker that cannot start does not kill the chain: the
            // rest still run, and the count at the end tells the story.
            log::warn!("chain worker {i} could not start: {e}");
            continue;
        }
        workers.push((wchan, assign.clone()));
    }
    if workers.is_empty() {
        return ChainEnd::Failed("no worker could be started".to_string());
    }
    agents.update(&app, &end_channel, |t| {
        t.detail = format!("{} worker(s) running", workers.len());
    });

    let mut done = 0usize;
    let mut failed = 0usize;
    let mut stopped = 0usize;
    let mut summaries: Vec<String> = Vec::new();
    for (wchan, assign) in &workers {
        match wait_child(&agents, &end_channel, wchan).await {
            WaitEnd::ChainStopped => {
                for (other, _) in &workers {
                    cancel_turn(&app, &chat, &agents, other).ok();
                }
                return ChainEnd::Stopped;
            }
            WaitEnd::Cap => {
                cancel_turn(&app, &chat, &agents, wchan).ok();
                agents.update(&app, &end_channel, |t| {
                    t.detail = format!("{} worker(s) running", workers.len());
                });
                failed += 1;
                summaries.push(format!("{}: wait cap expired", assign.title));
                continue;
            }
            WaitEnd::Terminal(status) => {
                let task = agents.get(wchan);
                let detail = task.as_ref().map(|t| t.detail.clone());
                match status {
                    TaskStatus::Done => done += 1,
                    TaskStatus::Failed => {
                        failed += 1;
                        summaries.push(format!(
                            "{}: failed ({})",
                            assign.title,
                            detail.unwrap_or_else(|| "no detail".to_string())
                        ));
                    }
                    _ => stopped += 1,
                }
                if let Some(result) = task.and_then(|t| t.result) {
                    summaries.push(format!("{}: {result}", assign.title));
                }
            }
        }
    }

    // ---- Reviewer (optional) ------------------------------------------
    let mut review_note = String::new();
    if let Some(wf_id) = reviewer {
        if is_stopped(&agents, &end_channel) {
            return ChainEnd::Stopped;
        }
        let Some(def) = crate::commands::workflows::review_workflows()
            .iter()
            .find(|w| w.id == wf_id)
        else {
            return ChainEnd::Failed("unknown reviewer workflow".to_string());
        };
        let root_for_mat = root.clone();
        let material = tokio::task::spawn_blocking(move || {
            crate::commands::workflows::review_material(&root_for_mat)
        })
        .await
        .map_err(|e| e.to_string());
        match material {
            Ok(Ok(material)) => {
                let review_channel = format!("{end_channel}/review/{wf_id}");
                let message = crate::commands::workflows::review_message(
                    def,
                    &crate::commands::workflows::fit_material(material, config.context_window),
                );
                if let Err(e) = start_turn(
                    app.clone(),
                    &chat,
                    agents.clone(),
                    review_channel.clone(),
                    TurnRequest {
                        config: config.clone(),
                        messages: vec![user_message(message)],
                        rules: None,
                        skill_names: None,
                        workspace_root: None,
                        web_tools: Some(false),
                        exec_tools: Some(false),
                        exec_scope: Some(scope.clone()),
                        auto_approve: false,
                        command_auto: false,
                        command_confined: false,
                        kind: "review".into(),
                        label: def.name.to_string(),
                        report_finding: true,
                        local_tools: None,
                        ui_language: None,
                        answer_symbols: false,
                        ssh_targets: false,
                        plan_mode: false,
                        parent: Some(end_channel.clone()),
                    },
                ) {
                    review_note = format!("; review could not start: {e}");
                } else {
                    agents.update(&app, &end_channel, |t| {
                        t.detail = format!("{done} worker(s) done, reviewing");
                    });
                    match wait_child(&agents, &end_channel, &review_channel).await {
                        WaitEnd::ChainStopped => {
                            cancel_turn(&app, &chat, &agents, &review_channel).ok();
                            return ChainEnd::Stopped;
                        }
                        WaitEnd::Cap => {
                            cancel_turn(&app, &chat, &agents, &review_channel).ok();
                            review_note = "; review hit the wait cap".to_string();
                        }
                        WaitEnd::Terminal(_) => {
                            // The reviewer's findings join the chain task
                            // (the audit chain's copy posture).
                            let found = agents
                                .get(&review_channel)
                                .map(|t| t.findings.clone())
                                .unwrap_or_default();
                            let n = found.len();
                            agents.update(&app, &end_channel, |t| {
                                for f in found {
                                    if t.findings.len() < crate::commands::agents::MAX_TASK_FINDINGS
                                    {
                                        t.findings.push(f);
                                    }
                                }
                            });
                            review_note = format!("; {n} review finding(s)");
                        }
                    }
                }
            }
            Ok(Err(e)) => review_note = format!("; review material failed: {e}"),
            Err(e) => review_note = format!("; review material task failed: {e}"),
        }
    }

    // ---- Close ----------------------------------------------------------
    let detail = format!(
        "{done} of {} worker(s) done{notes}{review}",
        workers.len(),
        notes = if failed > 0 || stopped > 0 {
            format!(", {failed} failed, {stopped} stopped")
        } else {
            String::new()
        },
        review = review_note,
    );
    let mut result = summaries.join("\n\n");
    if result.chars().count() > MAX_CHAIN_RESULT_CHARS {
        let cut: String = result.chars().take(MAX_CHAIN_RESULT_CHARS).collect();
        result = format!("{cut}\n…");
    }
    ChainEnd::Done {
        detail,
        result: Some(result),
    }
}

fn is_stopped(agents: &AgentState, id: &str) -> bool {
    agents.get(id).map(|t| t.status) == Some(TaskStatus::Stopped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assign(title: &str, instructions: &str) -> String {
        format!(
            "{{\"title\":{},\"instructions\":{}}}",
            serde_json::Value::String(title.to_string()),
            serde_json::Value::String(instructions.to_string())
        )
    }

    /// A well-formed assignment passes and keeps both fields trimmed.
    #[test]
    fn assign_worker_accepts_a_valid_call() {
        let got = parse_assign_worker(&assign("Fix the parser", "Read src/a.rs and fix it."), 0)
            .expect("valid");
        assert_eq!(got.title, "Fix the parser");
        assert_eq!(got.instructions, "Read src/a.rs and fix it.");
    }

    /// Malformed JSON, empty fields and overlong text all come back as
    /// tool-result errors, never panics.
    #[test]
    fn assign_worker_refuses_bad_calls() {
        assert!(parse_assign_worker("not json", 0).is_err());
        assert!(parse_assign_worker(&assign("", "x"), 0).is_err());
        assert!(parse_assign_worker(&assign("t", "  "), 0).is_err());
        let long = "x".repeat(MAX_TITLE_CHARS + 1);
        assert!(parse_assign_worker(&assign(&long, "x"), 0).is_err());
        let long = "y".repeat(MAX_INSTRUCTIONS_CHARS + 1);
        assert!(parse_assign_worker(&assign("t", &long), 0).is_err());
    }

    /// At the cap the planner is told to work with the workers it has.
    #[test]
    fn assign_worker_stops_at_the_cap() {
        let err = parse_assign_worker(&assign("t", "x"), MAX_CHAIN_WORKERS).expect_err("over cap");
        assert!(err.contains("8 workers"));
    }

    /// The report validates the same way.
    #[test]
    fn report_result_validates() {
        let ok = parse_report_result(&format!(
            "{{\"summary\":{}}}",
            serde_json::Value::String("Changed a.rs, tests pass.".into())
        ))
        .expect("valid");
        assert_eq!(ok, "Changed a.rs, tests pass.");
        assert!(parse_report_result("not json").is_err());
        assert!(
            parse_report_result(&format!(
                "{{\"summary\":{}}}",
                serde_json::Value::String("".into())
            ))
            .is_err()
        );
        let long = "z".repeat(MAX_SUMMARY_CHARS + 1);
        assert!(
            parse_report_result(&format!(
                "{{\"summary\":{}}}",
                serde_json::Value::String(long)
            ))
            .is_err()
        );
    }

    /// The role filters are exactly the planned sets: the planner only
    /// looks, the worker works but gets no browser, media or MCP tools.
    #[test]
    fn role_filters_match_the_plan() {
        for tool in [
            "read_file",
            "list_dir",
            "search",
            "web_search",
            "web_fetch",
            "assign_worker",
        ] {
            assert!(planner_allows(tool), "planner keeps {tool}");
        }
        for tool in [
            "write_file",
            "edit_file",
            "run_command",
            "report_result",
            "command_output",
        ] {
            assert!(worker_allows(tool), "worker keeps {tool}");
        }
        assert!(!planner_allows("write_file"));
        assert!(!planner_allows("run_command"));
        assert!(!worker_allows("assign_worker"));
        assert!(!worker_allows("preview"));
        assert!(!worker_allows("generate_image"));
        assert!(!worker_allows("mcp__x"));
    }

    /// Both first messages carry the goal; the worker's carries its own
    /// assignment title and instructions.
    #[test]
    fn messages_carry_goal_and_assignment() {
        let pm = planner_message("Do the thing", "/repo");
        assert!(pm.contains("Do the thing"));
        assert!(pm.contains("/repo"));
        let a = WorkerAssignment {
            title: "Worker one".into(),
            instructions: "Do one thing.".into(),
        };
        let wm = worker_message("Do the thing", &a);
        assert!(wm.contains("Do the thing"));
        assert!(wm.contains("Worker one"));
        assert!(wm.contains("Do one thing."));
        assert!(wm.contains("report_result"));
    }

    /// The specs name their tools and require their fields — the schema is
    /// the validation the parse functions mirror.
    #[test]
    fn specs_match_the_tools() {
        let a = assign_worker_spec();
        assert_eq!(a.name, ASSIGN_WORKER_TOOL);
        assert_eq!(a.input_schema["required"][0], serde_json::json!("title"));
        let r = report_result_spec();
        assert_eq!(r.name, REPORT_RESULT_TOOL);
        assert_eq!(r.input_schema["required"][0], serde_json::json!("summary"));
    }

    /// The unused end_channel binding guard: the chain id is what the task
    /// closes under (compiles = the closure below agrees with it).
    #[test]
    fn chain_channel_identity() {
        let end_channel = "chain-1".to_string();
        assert_eq!(format!("{end_channel}/planner"), "chain-1/planner");
        assert_eq!(format!("{end_channel}/worker/2"), "chain-1/worker/2");
        assert_eq!(
            format!("{end_channel}/review/security"),
            "chain-1/review/security"
        );
    }
}
