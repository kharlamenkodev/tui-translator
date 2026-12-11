//! System clipboard access isolated behind a shared, injectable seam.

use std::sync::Arc;
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

/// How long one-shot mode serves the Linux selection so a clipboard manager
/// can claim the content before the process exits.
#[cfg(target_os = "linux")]
const ONE_SHOT_WAIT: Duration = Duration::from_millis(500);

/// Error returned when the system clipboard cannot be reached or written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClipboardError {
    /// The clipboard or its display server (X11/Wayland) is unavailable.
    #[error("clipboard unavailable: {0}")]
    Unavailable(String),
}

/// Injectable clipboard-copy operation shared by the REPL and the CLI.
pub type ClipboardFn = Arc<dyn Fn(&str) -> Result<(), ClipboardError> + Send + Sync>;

/// Copies `text` to the system clipboard via a short-lived `arboard::Clipboard`.
///
/// On Linux, briefly serves the selection so a desktop clipboard manager can
/// take ownership before the one-shot process exits.
pub fn copy(text: &str) -> Result<(), ClipboardError> {
    let mut cb = arboard::Clipboard::new().map_err(unavailable)?;
    #[cfg(target_os = "linux")]
    {
        use arboard::SetExtLinux as _;
        cb.set()
            .wait_until(Instant::now() + ONE_SHOT_WAIT)
            .text(text.to_owned())
            .map_err(unavailable)
    }
    #[cfg(not(target_os = "linux"))]
    {
        cb.set_text(text).map_err(unavailable)
    }
}

fn unavailable(err: arboard::Error) -> ClipboardError {
    ClipboardError::Unavailable(err.to_string())
}

/// Long-lived clipboard handle for the interactive REPL.
///
/// Reusing one `arboard::Clipboard` keeps the Linux selection owner alive for
/// the life of the REPL instead of dropping the selection on every key press.
#[derive(Default)]
pub(crate) struct SystemClipboard {
    inner: Option<arboard::Clipboard>,
}

impl SystemClipboard {
    /// Creates a lazy handle that connects to the display on the first copy.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Copies `text`, establishing the clipboard connection on first use.
    pub(crate) fn copy(&mut self, text: &str) -> Result<(), ClipboardError> {
        if self.inner.is_none() {
            self.inner = Some(arboard::Clipboard::new().map_err(unavailable)?);
        }
        let cb = self
            .inner
            .as_mut()
            .ok_or_else(|| ClipboardError::Unavailable("clipboard unavailable".into()))?;
        cb.set_text(text).map_err(unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_error_has_a_clear_message() {
        let err = ClipboardError::Unavailable("no display".to_owned());
        assert_eq!(err.to_string(), "clipboard unavailable: no display");
    }
}
