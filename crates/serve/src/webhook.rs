//! The webhook (step 6.2): while the `webhook_url` setting is set, each notification event
//! (approval, question, finished, finding, idle, task) is posted there as JSON with the
//! state only:
//! `{"event","session","turn","state","kind"}`, never anything from the session. Posts go
//! out from one background thread, so the hub never waits for the network; a slow or
//! failing endpoint loses its posts (5 s each, at most 64 waiting), nothing else.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use ccboard_core::shell::{Alert, PageOp, Shell};

/// The JSON body of an alert.
pub fn payload(alert: &Alert) -> String {
    serde_json::to_string(alert).unwrap_or_default()
}

/// A Shell that posts alerts and hands everything else to the host's own Shell.
pub struct WebhookShell {
    inner: Arc<dyn Shell>,
    queue: SyncSender<(String, String)>,
}

impl WebhookShell {
    /// Wrap the host's Shell; starts the posting thread.
    pub fn new(inner: Arc<dyn Shell>) -> Self {
        let (queue, rx) = sync_channel::<(String, String)>(64);
        std::thread::spawn(move || {
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(5)))
                .build()
                .new_agent();
            while let Ok((url, body)) = rx.recv() {
                let sent = agent
                    .post(&url)
                    .header("Content-Type", "application/json")
                    .header("User-Agent", "ccboard")
                    .send(body);
                // the address only up to its host: a webhook URL often carries a secret
                let host = url.split('/').take(3).collect::<Vec<_>>().join("/");
                match sent {
                    Ok(r) => {
                        tracing::debug!(to = %host, status = r.status().as_u16(), "webhook posted")
                    }
                    Err(e) => tracing::warn!(to = %host, error = %e, "webhook post failed"),
                }
            }
        });
        Self { inner, queue }
    }
}

impl Shell for WebhookShell {
    fn notify(&self, title: &str, body: &str, session: &str, turn: u32) {
        self.inner.notify(title, body, session, turn);
    }
    fn open_url(&self, url: &str) {
        self.inner.open_url(url);
    }
    fn set_tray(&self, info: &ccboard_core::shell::TrayInfo) {
        self.inner.set_tray(info);
    }
    fn save_file(&self, name: &str, content: &[u8]) -> std::io::Result<Option<PathBuf>> {
        self.inner.save_file(name, content)
    }
    fn page(&self, id: &str, op: PageOp) {
        self.inner.page(id, op);
    }
    fn alert(&self, alert: &Alert) {
        // a full queue (a stuck endpoint) drops the post
        if self
            .queue
            .try_send((alert.url.clone(), payload(alert)))
            .is_err()
        {
            tracing::warn!(event = alert.event, "webhook queue full: post dropped");
        }
        self.inner.alert(alert);
    }
    fn recording(&self, on: bool) {
        // the tray's Recording item follows the settings screen (review SYS-1)
        self.inner.recording(on);
    }
    fn launch_at_login(&self, on: bool) {
        self.inner.launch_at_login(on);
    }
}
