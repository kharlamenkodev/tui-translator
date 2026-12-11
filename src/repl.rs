//! Full-screen interactive REPL (launched when `tran` runs with no arguments).

use std::io::{self, IsTerminal};
use std::sync::Arc;

use anyhow::Context;
// Direct `crossterm` dep enables the `event-stream` feature; same crate as `ratatui::crossterm`.
use crossterm::event::EventStream;
use futures_util::StreamExt;
use ratatui::Frame;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::layout::{Constraint, Layout};
use ratatui::widgets::{Block, Paragraph};
use ratatui_textarea::TextArea;
use tokio::sync::mpsc;

use crate::lang::{Direction, Lang, default_direction};
use crate::model::{DynTranslator, TranslateError, Translation};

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

/// Interactive REPL state: input buffer, active direction, status, and backend.
pub struct App {
    /// Single-line text input widget.
    pub input: TextArea<'static>,
    /// Direction of the most recent submission.
    pub direction: Direction,
    /// Current translation status.
    pub state: AppState,
    backend: DynTranslator,
}

impl App {
    /// Creates an idle REPL backed by `backend`.
    pub fn new(backend: DynTranslator) -> Self {
        let mut input = TextArea::default();
        input.set_block(Block::bordered().title("Input (Enter to translate)"));
        Self {
            input,
            direction: Direction {
                from: Lang::En,
                to: Lang::Ru,
            },
            state: AppState::Idle,
            backend,
        }
    }

    /// Returns the current input text joined across lines.
    pub fn input_text(&self) -> String {
        self.input.lines().join("\n")
    }

    /// Handles Enter: ignores blank input, otherwise updates the direction and
    /// transitions to [`AppState::Translating`], returning the direction to use.
    pub fn submit(&mut self) -> Option<Direction> {
        let text = self.input_text();
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let direction = default_direction(text);
        self.direction = direction;
        self.state = AppState::Translating;
        Some(direction)
    }

    /// Applies the outcome of a completed translation request to the state.
    pub fn apply_result(&mut self, result: Result<Translation, TranslateError>) {
        self.state = match result {
            Ok(translation) => AppState::Done(translation),
            Err(err) => AppState::Error(err.to_string()),
        };
    }

    /// Intercepts quit keys (Esc, Ctrl+C, `q`) and Enter, forwarding all other
    /// keys to the text input widget.
    pub fn handle_key(&mut self, key: KeyEvent) -> AppAction {
        match key.code {
            KeyCode::Esc => AppAction::Quit,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => AppAction::Quit,
            KeyCode::Char('q') => AppAction::Quit,
            KeyCode::Enter => match self.submit() {
                Some(direction) => AppAction::Submit(direction),
                None => AppAction::Continue,
            },
            _ => {
                self.input.input(key);
                AppAction::Continue
            }
        }
    }

    /// Draws the minimal placeholder UI (replaced by the polished layout in ticket 05).
    pub fn render(&self, frame: &mut Frame<'_>) {
        let [input_area, output_area] =
            Layout::vertical([Constraint::Length(3), Constraint::Min(1)]).areas(frame.area());
        frame.render_widget(&self.input, input_area);

        let cursor = self.input.screen_cursor();
        frame.set_cursor_position((
            input_area.x + 1 + cursor.col as u16,
            input_area.y + 1 + cursor.row as u16,
        ));

        let body = match &self.state {
            AppState::Idle => {
                "Type a phrase and press Enter (Esc, Ctrl+C, or q to quit)".to_owned()
            }
            AppState::Translating => "Translating…".to_owned(),
            AppState::Done(translation) => translation.primary.clone(),
            AppState::Error(message) => format!("Error: {message}"),
        };
        frame.render_widget(Paragraph::new(body), output_area);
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
    let (tx, mut rx) = mpsc::channel::<Result<Translation, TranslateError>>(8);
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
                            let result = backend
                                .translate(&text, direction.from, direction.to)
                                .await;
                            let _ = tx.send(result).await;
                        });
                    }
                    AppAction::Continue => {}
                },
                Some(Ok(_)) => {}
                Some(Err(err)) => return Err(err).context("terminal event stream failed"),
                None => break,
            },
            Some(result) = rx.recv() => app.apply_result(result),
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
            key(KeyCode::Char('q')),
        ] {
            assert_eq!(app.handle_key(quit), AppAction::Quit);
        }
        // Plain characters other than the quit key are forwarded to the input.
        assert_eq!(app.handle_key(key(KeyCode::Char('a'))), AppAction::Continue);
        assert_eq!(app.input_text(), "a");
    }
}
