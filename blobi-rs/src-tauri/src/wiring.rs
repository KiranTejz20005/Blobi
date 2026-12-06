//! Glue between workstream crates that must not depend on each other:
//! named-pipe server and phone server -> agents backend, plus quit-time cleanup.
use blobi_net::phone::{self, BoxFuture, PhoneAgentBackend, PhoneUi};
use blobi_net::pipe::{self, PipeAgentResponder, PipeHandlers};
use blobi_services::agents::{self, AgentResponder};
use serde_json::{Map, Value};
use std::sync::Arc;

fn responder(r: &Arc<dyn PipeAgentResponder>) -> AgentResponder {
    let reply = r.clone();
    let close = r.clone();
    AgentResponder::new(move |body| reply.reply(body)).with_on_close(move |cb| close.on_close(cb))
}

struct Pipe;
impl PipeHandlers for Pipe {
    fn apply_agent_event(&self, event: &Map<String, Value>, r: &Arc<dyn PipeAgentResponder>) -> bool {
        agents::apply_agent_event(&Value::Object(event.clone()), responder(r));
        true
    }
    fn apply_cursor_event(&self, event: &Map<String, Value>, r: &Arc<dyn PipeAgentResponder>) -> bool {
        agents::apply_cursor_event(&Value::Object(event.clone()), responder(r));
        true
    }
    fn resolve_pending_agent(&self, id: &str, decision: &str, input: Option<&Map<String, Value>>) -> Option<bool> {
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
        agents::get_session_transcript(id).into_iter().filter_map(|m| serde_json::to_value(m).ok()).collect()
    }
}

struct Ui;
impl PhoneUi for Ui {
    fn pick_files(&self, title: &str) -> Vec<String> {
        rfd::FileDialog::new()
            .set_title(title)
            .pick_files()
            .map(|v| v.into_iter().map(|p| p.to_string_lossy().into_owned()).collect())
            .unwrap_or_default()
    }
    fn warn(&self, title: &str, message: &str) {
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Warning).set_title(title).set_description(message).show();
    }
}

/// Call once the tokio runtime is up (inside `setup`).
pub fn start() {
    phone::configure_backend(Arc::new(Phone));
    phone::set_ui(Arc::new(Ui));
    // Phones see agent changes the moment the agents module broadcasts them.
    agents::on_agent_broadcast(|_| {
        // Agent activity shows on the notch: bring it up if it is asleep.
        crate::shell::native::wake();
        phone::broadcast_agents_to_phones()
    });
    pipe::start_named_pipe_server(Some(Arc::new(Pipe)));
}

/// Quit-time cleanup the workstreams left to the shell.
pub fn stop() {
    pipe::stop_named_pipe_server();
    agents::runner::stop_runner();
    blobi_win::desk::screentime::stop_screen_time();
    blobi_win::desk::screenshots::stop_screenshot_watch();
}
