//! Full-screen interactive REPL (launched when `tran` runs with no arguments).

use std::io::{self, IsTerminal};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
// Direct `crossterm` dep enables the `event-stream` feature; same crate as `ratatui::crossterm`.
use crossterm::event::EventStream;
use futures_util::StreamExt;
use ratatui::Frame;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::style::Style;
use ratatui::widgets::Block;
use ratatui_textarea::TextArea;
use tokio::sync::mpsc;

#[cfg(test)]
use crate::clipboard::ClipboardFn;
use crate::clipboard::{ClipboardError, SystemClipboard};
use crate::lang::{Direction, Lang, default_direction};
use crate::model::{DynTranslator, TranslateError, Translation};
use crate::render::{render, script_style};

struct TranslationOutcome {
    result: Result<Translation, TranslateError>,
    latency: Duration,
}

/// State of the translation shown below the input box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppState {
    /// Waiting for the user to enter a phrase.
    Idle,
    /// A translation request is currently in flight.
    Translating,
    /// The most recent translation succeeded.
    Done(Translation),
    /// The most recent translation failed with the given message.
    Error(String),
}

/// Action requested by a key press in the REPL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppAction {
    /// Keep running the event loop.
    Continue,
    /// Submit a translation request for the detected direction.
    Submit(Direction),
    /// Exit the REPL and restore the terminal.
    Quit,
}

/// Outcome of the most recent copy attempt, shown in the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyNotice {
    /// The primary translation was copied to the clipboard.
    Copied,
    /// The clipboard could not be reached (e.g. no display server).
    Unavailable(String),
}

/// Clipboard writer used by the REPL: a persistent OS handle or a test stub.
enum ClipboardSource {
    System(SystemClipboard),
    #[cfg(test)]
    Injected(ClipboardFn),
}

/// Interactive REPL state: input buffer, active direction, status, and backend.
pub struct App {
    /// Single-line text input widget.
    pub input: TextArea<'static>,
    /// Direction of the most recent submission.
    pub direction: Direction,
    /// Current translation status.
    pub state: AppState,
    /// Round-trip latency of the most recent translation request, if any.
    pub latency: Option<Duration>,
    /// Feedback from the most recent Ctrl+Y copy attempt, if any.
    pub copy_notice: Option<CopyNotice>,
    pub(crate) backend: DynTranslator,
    clipboard: ClipboardSource,
}

impl App {
    /// Creates an idle REPL backed by `backend` using the system clipboard.
    pub fn new(backend: DynTranslator) -> Self {
        Self::base(backend, ClipboardSource::System(SystemClipboard::new()))
    }

    /// Creates an idle REPL with an injected clipboard operation (test seam).
    #[cfg(test)]
    pub(crate) fn with_clipboard(backend: DynTranslator, clipboard: ClipboardFn) -> Self {
        Self::base(backend, ClipboardSource::Injected(clipboard))
    }

    fn base(backend: DynTranslator, clipboard: ClipboardSource) -> Self {
        let mut input = TextArea::default();
        input.set_block(Block::default());
        input.set_cursor_line_style(Style::default());
        input.set_style(script_style(""));
        Self {
            input,
            direction: Direction {
                from: Lang::En,
                to: Lang::Ru,
            },
            state: AppState::Idle,
            latency: None,
            copy_notice: None,
            backend,
            clipboard,
        }
    }

    /// Returns the current input text joined across lines.
    pub fn input_text(&self) -> String {
        self.input.lines().join("\n")
    }

    /// Handles Enter: auto-detects the direction from the input script and
    /// submits toward the other language (no-op for blank input).
    pub fn submit(&mut self) -> Option<Direction> {
        let direction = default_direction(&self.input_text());
        self.submit_toward(direction)
    }

    /// Submits the current text toward an explicit `direction`, preserving it
    /// instead of re-running script auto-detection (used by the Tab toggle).
    fn submit_toward(&mut self, direction: Direction) -> Option<Direction> {
        let text = self.input_text();
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        self.input.set_style(script_style(text));
        self.direction = direction;
        self.state = AppState::Translating;
        self.latency = None;
        self.copy_notice = None;
        Some(direction)
    }

    /// Flips the active direction and re-submits the current text toward it.
    fn toggle(&mut self) -> AppAction {
        let flipped = self.direction.flipped();
        match self.submit_toward(flipped) {
            Some(direction) => AppAction::Submit(direction),
            None => {
                self.direction = flipped;
                AppAction::Continue
            }
        }
    }

    /// Copies the current primary translation via the active clipboard handle.
    fn copy_primary(&mut self) -> AppAction {
        if let AppState::Done(translation) = &self.state {
            let result = match &mut self.clipboard {
                ClipboardSource::System(cb) => cb.copy(&translation.primary),
                #[cfg(test)]
                ClipboardSource::Injected(copy) => copy(&translation.primary),
            };
            self.copy_notice = Some(match result {
                Ok(()) => CopyNotice::Copied,
                Err(ClipboardError::Unavailable(reason)) => CopyNotice::Unavailable(reason),
            });
        }
        AppAction::Continue
    }

    /// Applies the outcome of a completed translation request to the state.
    pub fn apply_result(&mut self, result: Result<Translation, TranslateError>) {
        self.state = match result {
            Ok(translation) => AppState::Done(translation),
            Err(err) => AppState::Error(err.to_string()),
        };
    }

    /// Intercepts quit keys (Esc, Ctrl+C), copy (Ctrl+Y), direction toggle
    /// (Tab), and Enter, forwarding all other keys to the text input widget.
    pub fn handle_key(&mut self, key: KeyEvent) -> AppAction {
        if key.kind != KeyEventKind::Press {
            return AppAction::Continue;
        }
        match key.code {
            KeyCode::Esc => AppAction::Quit,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => AppAction::Quit,
            KeyCode::Char('y') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.copy_primary()
            }
            KeyCode::Tab => self.toggle(),
            KeyCode::Enter => match self.submit() {
                Some(direction) => AppAction::Submit(direction),
                None => AppAction::Continue,
            },
            _ => {
                self.input.input(key);
                self.input.set_style(script_style(&self.input_text()));
                AppAction::Continue
            }
        }
    }

    /// Draws the shared polished layout (mockup 4).
    pub fn render(&self, frame: &mut Frame<'_>) {
        render(frame, self);
    }
}

/// Runs the full-screen interactive REPL using the shared translation backend.
///
/// Requires an interactive terminal on stdin and stdout; returns an error
/// before writing any escape codes when run without a TTY.
pub async fn run(backend: DynTranslator) -> anyhow::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        anyhow::bail!("interactive REPL requires a terminal");
    }
    enable_raw_mode().context("failed to enter raw mode (interactive REPL requires a terminal)")?;
    let mut stdout = io::stdout();
    if let Err(err) = execute!(stdout, EnterAlternateScreen) {
        let _ = disable_raw_mode();
        return Err(err).context("failed to enter the alternate screen");
    }
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let result = event_loop(&mut terminal, backend).await;
    let restore = restore_terminal(&mut terminal);
    result.and(restore)
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> anyhow::Result<()> {
    disable_raw_mode().context("failed to leave raw mode")?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)
        .context("failed to leave the alternate screen")?;
    terminal.show_cursor().ok();
    Ok(())
}

async fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    backend: DynTranslator,
) -> anyhow::Result<()> {
    let mut app = App::new(backend);
    let mut events = EventStream::new();
    let (tx, mut rx) = mpsc::channel::<TranslationOutcome>(8);
    terminal.draw(|frame| app.render(frame))?;

    loop {
        tokio::select! {
            event = events.next() => match event {
                Some(Ok(Event::Key(key))) => match app.handle_key(key) {
                    AppAction::Quit => break,
                    AppAction::Submit(direction) => {
                        let text = app.input_text();
                        let text = text.trim().to_owned();
                        let backend = Arc::clone(&app.backend);
                        let tx = tx.clone();
                        tokio::spawn(async move {
                            let started = Instant::now();
                            let result = backend
                                .translate(&text, direction.from, direction.to)
                                .await;
                            let outcome = TranslationOutcome {
                                result,
                                latency: started.elapsed(),
                            };
                            let _ = tx.send(outcome).await;
                        });
                    }
                    AppAction::Continue => {}
                },
                Some(Ok(_)) => {}
                Some(Err(err)) => return Err(err).context("terminal event stream failed"),
                None => break,
            },
            Some(TranslationOutcome { result, latency }) = rx.recv() => {
                app.latency = Some(latency);
                app.apply_result(result);
            },
        }
        terminal.draw(|frame| app.render(frame))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;

    #[derive(Default)]
    struct FakeTranslator {
        calls: Mutex<Vec<(String, Lang, Lang)>>,
    }

    #[async_trait]
    impl Translator for FakeTranslator {
        fn name(&self) -> &'static str {
            "Fake"
        }

        async fn translate(
            &self,
            text: &str,
            from: Lang,
            to: Lang,
        ) -> Result<Translation, TranslateError> {
            self.calls
                .lock()
                .expect("calls lock is not poisoned")
                .push((text.to_owned(), from, to));
            Ok(Translation {
                primary: format!("translated: {text}"),
                alternatives: Vec::new(),
                served_by: self.name(),
            })
        }
    }

    use crate::model::Translator;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn sample_translation() -> Translation {
        Translation {
            primary: "Привет".to_owned(),
            alternatives: Vec::new(),
            served_by: "Fake",
        }
    }

    #[test]
    fn enter_with_empty_input_sends_no_request() {
        let backend = Arc::new(FakeTranslator::default());
        let mut app = App::new(backend.clone());
        assert_eq!(app.handle_key(key(KeyCode::Enter)), AppAction::Continue);
        assert_eq!(app.state, AppState::Idle);

        app.input.insert_str("   ");
        assert_eq!(app.handle_key(key(KeyCode::Enter)), AppAction::Continue);
        assert_eq!(app.state, AppState::Idle);
        assert!(backend.calls.lock().expect("calls lock").is_empty());
    }

    #[test]
    fn enter_with_text_sets_translating() {
        let backend = Arc::new(FakeTranslator::default());
        let mut app = App::new(backend);
        for ch in "Hello".chars() {
            assert_eq!(app.handle_key(key(KeyCode::Char(ch))), AppAction::Continue);
        }
        assert_eq!(app.input_text(), "Hello");
        assert_eq!(
            app.handle_key(key(KeyCode::Enter)),
            AppAction::Submit(Direction {
                from: Lang::En,
                to: Lang::Ru,
            })
        );
        assert_eq!(app.state, AppState::Translating);

        app.input.clear();
        app.input.insert_str("Привет");
        assert_eq!(
            app.submit(),
            Some(Direction {
                from: Lang::Ru,
                to: Lang::En,
            })
        );
        assert_eq!(app.direction.from, Lang::Ru);
    }

    #[test]
    fn a_success_sets_done() {
        let backend = Arc::new(FakeTranslator::default());
        let mut app = App::new(backend);
        app.state = AppState::Translating;
        let translation = sample_translation();
        app.apply_result(Ok(translation.clone()));
        assert_eq!(app.state, AppState::Done(translation));
    }

    #[test]
    fn an_error_sets_the_error_state() {
        let backend = Arc::new(FakeTranslator::default());
        let mut app = App::new(backend);
        app.state = AppState::Translating;
        app.apply_result(Err(TranslateError::Quota));
        assert_eq!(app.state, AppState::Error("quota exceeded".to_owned()));
    }

    #[test]
    fn quit_key_exits() {
        let backend = Arc::new(FakeTranslator::default());
        let mut app = App::new(backend);
        for quit in [
            key(KeyCode::Esc),
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        ] {
            assert_eq!(app.handle_key(quit), AppAction::Quit);
        }
        assert_eq!(app.input_text(), "");

        // Plain `q` and `y` are ordinary input characters, never quit/copy.
        let mut app = App::new(Arc::new(FakeTranslator::default()));
        for ch in "question".chars() {
            assert_eq!(app.handle_key(key(KeyCode::Char(ch))), AppAction::Continue);
        }
        assert_eq!(app.input_text(), "question");
        assert_eq!(app.state, AppState::Idle);
        assert_eq!(app.copy_notice, None);
    }

    #[test]
    fn non_press_key_events_are_ignored() {
        let backend = Arc::new(FakeTranslator::default());
        let copied = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&copied);
        let mut app = App::with_clipboard(
            backend,
            Arc::new(move |text| {
                sink.lock().expect("copied lock").push(text.to_owned());
                Ok(())
            }),
        );
        app.state = AppState::Done(sample_translation());

        for code in [
            KeyCode::Esc,
            KeyCode::Char('c'),
            KeyCode::Char('y'),
            KeyCode::Enter,
        ] {
            let release =
                KeyEvent::new_with_kind(code, KeyModifiers::CONTROL, KeyEventKind::Release);
            assert_eq!(app.handle_key(release), AppAction::Continue);
        }
        assert!(copied.lock().expect("copied lock").is_empty());
        assert_eq!(app.copy_notice, None);
        assert_eq!(app.state, AppState::Done(sample_translation()));
    }

    #[test]
    fn tab_flips_the_direction() {
        let backend = Arc::new(FakeTranslator::default());
        let mut app = App::new(backend);
        let en_ru = Direction {
            from: Lang::En,
            to: Lang::Ru,
        };
        let ru_en = Direction {
            from: Lang::Ru,
            to: Lang::En,
        };
        assert_eq!(app.direction, en_ru);

        // Toggling with empty input updates the visible chip without submitting.
        assert_eq!(app.handle_key(key(KeyCode::Tab)), AppAction::Continue);
        assert_eq!(app.direction, ru_en);
        assert_eq!(app.state, AppState::Idle);

        app.input.insert_str("Привет");
        assert_eq!(app.handle_key(key(KeyCode::Tab)), AppAction::Submit(en_ru));
        assert_eq!(app.direction, en_ru);
        assert_eq!(app.handle_key(key(KeyCode::Tab)), AppAction::Submit(ru_en));
        assert_eq!(app.direction, ru_en);
    }

    #[tokio::test]
    async fn tab_resubmits_toward_the_flipped_direction() {
        let backend = Arc::new(FakeTranslator::default());
        let mut app = App::new(backend.clone());
        app.input.insert_str("Hello");

        let AppAction::Submit(initial) = app.handle_key(key(KeyCode::Enter)) else {
            panic!("Enter with text should submit");
        };
        let result = backend
            .translate(&app.input_text(), initial.from, initial.to)
            .await;
        app.apply_result(result);

        let flipped = Direction {
            from: Lang::Ru,
            to: Lang::En,
        };
        assert_eq!(
            app.handle_key(key(KeyCode::Tab)),
            AppAction::Submit(flipped)
        );
        assert_eq!(app.direction, flipped);
        assert_eq!(app.state, AppState::Translating);
        assert_eq!(app.input_text(), "Hello");

        let result = backend
            .translate(&app.input_text(), app.direction.from, app.direction.to)
            .await;
        app.apply_result(result);
        assert_eq!(
            backend.calls.lock().expect("calls lock").as_slice(),
            [
                ("Hello".to_owned(), Lang::En, Lang::Ru),
                ("Hello".to_owned(), Lang::Ru, Lang::En),
            ]
        );
    }

    #[test]
    fn copy_sends_the_current_primary_to_the_clipboard_stub() {
        let backend = Arc::new(FakeTranslator::default());
        let copied = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&copied);
        let clipboard: ClipboardFn = Arc::new(move |text| {
            sink.lock().expect("copied lock").push(text.to_owned());
            Ok(())
        });
        let mut app = App::with_clipboard(backend, clipboard);
        let ctrl_y = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL);

        // Copying before a translation completes is a no-op.
        assert_eq!(app.handle_key(ctrl_y), AppAction::Continue);
        assert!(copied.lock().expect("copied lock").is_empty());

        app.input.insert_str("Hello");
        app.handle_key(key(KeyCode::Enter));
        app.apply_result(Ok(sample_translation()));

        // Plain `y` goes to the input buffer rather than the clipboard.
        assert_eq!(app.handle_key(key(KeyCode::Char('y'))), AppAction::Continue);
        assert_eq!(app.input_text(), "Helloy");
        assert!(copied.lock().expect("copied lock").is_empty());
        assert_eq!(app.copy_notice, None);

        assert_eq!(app.handle_key(ctrl_y), AppAction::Continue);
        assert_eq!(app.copy_notice, Some(CopyNotice::Copied));
        assert_eq!(copied.lock().expect("copied lock").as_slice(), ["Привет"]);
    }

    #[test]
    fn copy_failure_is_non_fatal_and_recorded_in_state() {
        let backend = Arc::new(FakeTranslator::default());
        let clipboard: ClipboardFn =
            Arc::new(|_| Err(ClipboardError::Unavailable("no display".to_owned())));
        let mut app = App::with_clipboard(backend, clipboard);
        app.state = AppState::Done(sample_translation());

        let ctrl_y = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL);
        assert_eq!(app.handle_key(ctrl_y), AppAction::Continue);
        assert_eq!(
            app.copy_notice,
            Some(CopyNotice::Unavailable("no display".to_owned()))
        );
        assert_eq!(app.state, AppState::Done(sample_translation()));
    }
}
