//! Native actions the board asks for through frames (PLAN 7.7). The desktop app
//! implements them with Tauri plugins; `ccboard serve` and tests use [`NoopShell`].

use std::path::PathBuf;

use crate::follow::LiveState;

/// What a web page pane asks the desktop app to do with its child webview (step 4.3).
/// The board shows a page in a browser tab with an iframe and sends none of these.
#[derive(Debug, Clone, PartialEq)]
pub enum PageOp {
    /// Create the webview or move it: the page at `url`, over the pane's rectangle (CSS
    /// px from the window's top left).
    Show {
        /// An `http` or `https` address.
        url: String,
        /// Left edge.
        x: f64,
        /// Top edge.
        y: f64,
        /// Width.
        w: f64,
        /// Height.
        h: f64,
    },
    /// Hide it, keeping the page (a menu or a screen is over the board).
    Hide,
    /// Close it and free its memory (the pane is hidden or gone).
    Close,
    /// The page's history: one step back.
    Back,
    /// Load the page again.
    Reload,
    /// Close every page webview (the board loaded again).
    CloseAll,
}

/// One of the four notification events, for a webhook (step 6.2): the state only, never
/// anything from the session. The server posts it; the core has no network code.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Alert {
    /// `approval`, `question`, `finished` or `finding`.
    pub event: &'static str,
    /// The session's id.
    pub session: String,
    /// The turn it is about.
    pub turn: u32,
    /// Claude's state: `needs_approval`, `needs_input`, `your_turn`, `working`...
    pub state: String,
    /// For a finding, `danger` or `secret`; else none.
    pub kind: Option<&'static str>,
    /// Where to post it: the `webhook_url` setting.
    #[serde(skip)]
    pub url: String,
}

/// What the host can do that a web page cannot.
pub trait Shell: Send + Sync {
    /// Show a system notification; clicking it opens the board on that session and turn.
    fn notify(&self, title: &str, body: &str, session: &str, turn: u32);
    /// Open a URL in the system browser.
    fn open_url(&self, url: &str);
    /// Show Claude's state in the tray icon.
    fn set_tray_state(&self, state: LiveState);
    /// Ask where to save a file and save it; `None` when the user cancelled.
    fn save_file(&self, suggested_name: &str, content: &[u8]) -> std::io::Result<Option<PathBuf>>;
    /// A web page pane's webview (`id`: letters, digits, `-` and `_`). Hosts without
    /// webviews do nothing.
    fn page(&self, _id: &str, _op: PageOp) {}
    /// A notification event while the `webhook_url` setting is set. Hosts without network
    /// code do nothing.
    fn alert(&self, _alert: &Alert) {}
}

/// A shell that does nothing (the browser downloads exports itself).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopShell;

impl Shell for NoopShell {
    fn notify(&self, _title: &str, _body: &str, _session: &str, _turn: u32) {}
    fn open_url(&self, _url: &str) {}
    fn set_tray_state(&self, _state: LiveState) {}
    fn save_file(
        &self,
        _suggested_name: &str,
        _content: &[u8],
    ) -> std::io::Result<Option<PathBuf>> {
        Ok(None)
    }
}
