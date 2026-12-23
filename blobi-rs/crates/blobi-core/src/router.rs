use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

pub type Args = Vec<Value>;

/// Who called: the window's label ("notch-<n>", "settings", "companion-<id>").
#[derive(Clone, Debug)]
pub struct Caller {
    pub window: String,
}

type BoxFut = Pin<Box<dyn Future<Output = Result<Value, String>> + Send>>;
type Handler = Arc<dyn Fn(Caller, Args) -> BoxFut + Send + Sync>;

#[derive(Default, Clone)]
pub struct Router {
    handlers: HashMap<String, Handler>,
}

impl Router {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register an async handler. Used for both `ipcRenderer.invoke` and `.send`
    /// channels (a `send` simply discards the result).
    pub fn handle<F, Fut>(&mut self, channel: &str, f: F)
    where
        F: Fn(Caller, Args) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Value, String>> + Send + 'static,
    {
        let h: Handler = Arc::new(move |c, a| Box::pin(f(c, a)));
        if self.handlers.insert(channel.to_string(), h).is_some() {
            panic!("IPC channel registered twice: {channel}");
        }
    }

    /// Register a plain synchronous handler.
    pub fn handle_sync<F>(&mut self, channel: &str, f: F)
    where
        F: Fn(Caller, Args) -> Result<Value, String> + Send + Sync + 'static,
    {
        let f = Arc::new(f);
        self.handle(channel, move |c, a| {
            let f = f.clone();
            async move { f(c, a) }
        });
    }

    pub async fn dispatch(
        &self,
        channel: &str,
        caller: Caller,
        args: Args,
    ) -> Result<Value, String> {
        match self.handlers.get(channel) {
            Some(h) => h(caller, args).await,
            None => Err(format!("No handler registered for '{channel}'")),
        }
    }

    pub fn has(&self, channel: &str) -> bool {
        self.handlers.contains_key(channel)
    }

    /// Sorted channel list, used by the parity audit.
    pub fn channels(&self) -> Vec<String> {
        let mut v: Vec<String> = self.handlers.keys().cloned().collect();
        v.sort();
        v
    }
}
