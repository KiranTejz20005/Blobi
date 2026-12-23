//! The service crates: registering their channels, connecting them to each other, stopping them.
use crate::core::{Core, ShellHost};
use crate::updater::{self, Updater};
use crate::{app, companion, dialogs, display, hotkeys, notch};
use blobi_core::{arg, json, Caller, Router, SharedHost, Store, Value};
use blobi_net::phone::{self, BoxFuture, PhoneAgentBackend, PhoneUi};
use blobi_net::pipe::{self, PipeAgentResponder, PipeHandlers};
use blobi_services::agents::{self, AgentResponder};
use serde_json::Map;
use std::sync::Arc;

/// Builds the router and starts the services. Takes a while (it reads files and waits for a hotkey),
/// so it runs on a blocking thread of the runtime, which is also what makes the services use that
/// runtime and not start their own.
pub fn start(core: &Arc<Core>, updater: &Arc<Updater>) -> Router {
    let mut r = Router::new();
    app::register(&mut r, core);
    notch::register(&mut r, core);
    display::register(&mut r, core);
    companion::register(&mut r, core);
    hotkeys::register(&mut r, core);
    updater::register(&mut r, core, updater);

    let host: SharedHost = Arc::new(ShellHost(core.clone()));
    let store = core.store.clone();
    if core.sandbox {
        register_sandboxed(&mut r, host, store);
    } else {
        blobi_win::register(&mut r, host.clone(), store.clone());
        blobi_net::register(&mut r, host.clone(), store.clone());
        blobi_services::register(&mut r, host, store);
        agents::on_agent_broadcast(|_| phone::broadcast_agents_to_phones());
        pipe::start_named_pipe_server(Some(Arc::new(Pipe)));
    }
    phone::configure_backend(Arc::new(Phone));
    phone::set_ui(Arc::new(Ui));
    r
}

/// The same channels without what the crates start by themselves: the Flow hotkey and clipboard
/// listener, the activity watch (toast access, WMI), the agent hooks in the user's Claude and Cursor
/// settings, the hook server, the pipe and the phone server.
fn register_sandboxed(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    use blobi_services::{data, feeds};
    use blobi_win::{desk, media, telemetry};
    macro_rules! each {
        ($($module:path),+ $(,)?) => {{
            $({ use $module as m; let _ = m::register(r, host.clone(), store.clone()); })+
        }};
    }
    each!(
        telemetry::notifications,
        telemetry::usage,
        telemetry::network,
        telemetry::battery,
        telemetry::volume,
        telemetry::devtools,
        telemetry::privacy,
        telemetry::system,
        media,
        desk::apps,
        desk::files,
        desk::clipboard,
        desk::flow,
        desk::screentime,
        desk::screenshots,
        agents::runner,
        agents::limits,
        agents::github,
        data,
        feeds,
        phone,
    );
    // Looking at the pairing code starts the phone server, unless it has been turned off.
    let off = r.dispatch(
        "phone:toggle",
        Caller {
            window: String::new(),
        },
        vec![json!(false)],
    );
    let _ = tokio::runtime::Handle::current().block_on(off);

    // agents::register writes the hooks and opens the server before anything else, so its channels
    // are put together here from the parts that are public. Nothing feeds them sessions.
    r.handle_sync("agents:get", |_c, _a| {
        Ok(json!({
            "sessions": agents::get_agent_sessions_snapshot(),
            // Not looked up: that reads the user's Claude settings, and nothing is connected here.
            "connected": false,
            "setupError": Value::Null,
        }))
    });
    r.handle_sync("agents:transcript", |_c, a| {
        let transcript = arg::<String>(&a, 0).map(|id| agents::get_session_transcript(&id));
        serde_json::to_value(transcript.unwrap_or_default()).map_err(|e| e.to_string())
    });
    r.handle_sync("agents:get-diffs", |_c, _a| Ok(json!([])));
    r.handle_sync("agents:decide", |_c, _a| Ok(Value::Null));
    for channel in [
        "agents:send",
        "agents:connect",
        "agents:disconnect",
        "agents:open-diff-file",
    ] {
        r.handle_sync(channel, move |_c, _a| Err(not_in_sandbox(channel)));
    }
}

fn not_in_sandbox(channel: &str) -> String {
    format!("{channel} is off in the sandbox")
}

/// What a sandboxed shell answers itself, for channels whose own handler would open a port, ask for
/// consent or run Claude in the user's account.
pub fn sandbox_reply(
    store: &Store,
    channel: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    let off = |v: Option<&Value>| matches!(v, None | Some(Value::Null | Value::Bool(false)));
    match channel {
        "phone:toggle" | "phone:toggle-global-sharing" if off(args.first()) => None,
        "phone:toggle" | "phone:toggle-global-sharing" | "runner:start" | "runner:send" => {
            Some(Err(not_in_sandbox(channel)))
        }
        // What it returns when the user has not agreed.
        "ai:limits" if store.get("aiConsent") != json!(true) => Some(Ok(json!([]))),
        _ => None,
    }
}

/// Everything `window-all-closed` stopped in main.ts.
pub fn stop(core: &Core) {
    // The tunnel with it.
    phone::stop_phone_remote();
    pipe::stop_named_pipe_server();
    agents::runner::stop_runner();
    blobi_win::media::smtc::stop_smtc();
    blobi_win::desk::speech::stop();
    blobi_win::telemetry::headphones::stop();
    blobi_win::telemetry::activity::stop();
    blobi_win::telemetry::privacy::stop();
    blobi_win::desk::screentime::stop_screen_time();
    blobi_win::desk::screenshots::stop_screenshot_watch();
    core.store.flush();
}

fn responder(r: &Arc<dyn PipeAgentResponder>) -> AgentResponder {
    let (reply, close) = (r.clone(), r.clone());
    AgentResponder::new(move |body| reply.reply(body)).with_on_close(move |cb| close.on_close(cb))
}

struct Pipe;
impl PipeHandlers for Pipe {
    fn apply_agent_event(
        &self,
        event: &Map<String, Value>,
        r: &Arc<dyn PipeAgentResponder>,
    ) -> bool {
        agents::apply_agent_event(&Value::Object(event.clone()), responder(r));
        true
    }
    fn apply_cursor_event(
        &self,
        event: &Map<String, Value>,
        r: &Arc<dyn PipeAgentResponder>,
    ) -> bool {
        agents::apply_cursor_event(&Value::Object(event.clone()), responder(r));
        true
    }
    fn resolve_pending_agent(
        &self,
        id: &str,
        decision: &str,
        input: Option<&Map<String, Value>>,
    ) -> Option<bool> {
        let input = input.map(|m| Value::Object(m.clone()));
        Some(agents::resolve_pending_agent(id, decision, input.as_ref()))
    }
    fn agent_sessions_snapshot(&self) -> Option<Vec<Value>> {
        Some(agents::get_agent_sessions_snapshot())
    }
}

struct Phone;
impl PhoneAgentBackend for Phone {
    fn resolve_pending_agent(&self, id: &str, decision: &str, input: Option<Value>) -> bool {
        agents::resolve_pending_agent(id, decision, input.as_ref())
    }
    fn agent_sessions_snapshot(&self) -> Vec<Value> {
        agents::get_agent_sessions_snapshot()
    }
    fn send_agent_message<'a>(&'a self, id: &'a str, text: &'a str) -> BoxFuture<'a, bool> {
        Box::pin(agents::send_agent_message(id, text))
    }
    fn transcript(&self, id: &str) -> Vec<Value> {
        let messages = agents::get_session_transcript(id);
        messages
            .into_iter()
            .filter_map(|m| serde_json::to_value(m).ok())
            .collect()
    }
}

struct Ui;
impl PhoneUi for Ui {
    fn pick_files(&self, title: &str) -> Vec<String> {
        let paths = dialogs::pick_files(title);
        paths
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }
    fn warn(&self, title: &str, message: &str) {
        dialogs::warn(title, message);
    }
}
