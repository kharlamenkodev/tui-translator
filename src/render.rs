//! Shared "Polished" (mockup 4) rendering for the interactive REPL and one-shot CLI.

use std::fmt::Write as _;
use std::time::Duration;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use crate::lang::{Direction, Lang};
use crate::model::Translation;
use crate::repl::{App, AppState, CopyNotice};

// Mockup 4 palette (GitHub-dark inspired, from `.scratch/tui-translator/mockups/mockups.html`).
const CHIP_BG: Color = Color::Rgb(0x1f, 0x6f, 0xeb);
const CHIP_FG: Color = Color::Rgb(0xff, 0xff, 0xff);
const CYRILLIC_FG: Color = Color::Rgb(0xa5, 0xd6, 0xff);
const LATIN_FG: Color = Color::Rgb(0xe6, 0xed, 0xf3);
const ACCENT: Color = Color::Rgb(0x79, 0xc0, 0xff);
const MUTED: Color = Color::Rgb(0x6e, 0x76, 0x81);
const ALT_LABEL: Color = Color::Rgb(0x8b, 0x94, 0x9e);
const STATUS_FG: Color = Color::Rgb(0x3f, 0xb9, 0x50);
const ERROR_FG: Color = Color::Rgb(0xff, 0x7b, 0x72);

/// Display-column width reserved for the target language tag before the primary text.
const TARGET_TAG_WIDTH: usize = 9;
/// Static copy hint naming the REPL's copy shortcut (`Ctrl+Y`).
const COPY_HINT: &str = "Copy (Ctrl+Y)";
/// One-shot copy hint naming the CLI flag instead of the REPL shortcut.
const ONE_SHOT_COPY_HINT: &str = "Copy (--copy)";

/// Renders a translation as plain UTF-8 text: primary first, then alternatives.
///
/// Contains no ANSI escape sequences; used for piped / non-TTY stdout.
pub fn render_plain(t: &Translation) -> String {
    let mut out = t.primary.clone();
    for alt in &t.alternatives {
        out.push('\n');
        out.push_str(alt);
    }
    out
}

/// Renders the source and translation with truecolor ANSI escapes mirroring the polished layout.
pub fn render_colored(
    source: &str,
    t: &Translation,
    dir: Direction,
    latency: Option<Duration>,
) -> String {
    [
        top_bar(dir),
        language_tag(dir.from),
        source_line(source),
        target_line(dir.to, &t.primary, primary_style(&t.primary)),
        alternatives_line(&t.alternatives, Some(ONE_SHOT_COPY_HINT)),
        status_line(t.served_by, latency, None),
    ]
    .iter()
    .map(line_to_ansi)
    .collect::<Vec<_>>()
    .join("\n")
}

/// Draws the interactive polished layout: top bar, source input, target, alternatives, status.
pub fn render(frame: &mut Frame<'_>, app: &App) {
    let [
        top_area,
        _spacer_top,
        source_tag_area,
        source_input_area,
        _spacer_mid,
        target_area,
        _spacer_bottom,
        alts_area,
        status_area,
        _rest,
    ] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(frame.area());

    frame.render_widget(Paragraph::new(top_bar(app.direction)), top_area);
    frame.render_widget(
        Paragraph::new(language_tag(app.direction.from)),
        source_tag_area,
    );
    frame.render_widget(&app.input, source_input_area);

    let (target_text, target_style) = match &app.state {
        AppState::Idle => (String::new(), Style::default().fg(MUTED)),
        AppState::Translating => (
            "Translating…".to_owned(),
            Style::default().fg(MUTED).add_modifier(Modifier::ITALIC),
        ),
        AppState::Done(translation) => (
            translation.primary.clone(),
            primary_style(&translation.primary),
        ),
        AppState::Error(message) => (format!("Error: {message}"), Style::default().fg(ERROR_FG)),
    };
    frame.render_widget(
        Paragraph::new(target_line(app.direction.to, &target_text, target_style)),
        target_area,
    );

    let alternatives = match &app.state {
        AppState::Done(translation) => translation.alternatives.as_slice(),
        _ => &[],
    };
    frame.render_widget(
        Paragraph::new(alternatives_line(alternatives, Some(COPY_HINT))),
        alts_area,
    );

    let served_by = match &app.state {
        AppState::Done(translation) => translation.served_by,
        _ => app.backend.name(),
    };
    frame.render_widget(
        Paragraph::new(status_line(
            served_by,
            app.latency,
            app.copy_notice.as_ref(),
        )),
        status_area,
    );

    let cursor = app.input.screen_cursor();
    frame.set_cursor_position((
        source_input_area.x + cursor.col as u16,
        source_input_area.y + cursor.row as u16,
    ));
}

/// Picks a foreground style from the dominant script (Cyrillic vs. Latin).
pub(crate) fn script_style(text: &str) -> Style {
    let cyrillic = text.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c));
    let fg = if cyrillic { CYRILLIC_FG } else { LATIN_FG };
    Style::default().fg(fg)
}

fn primary_style(text: &str) -> Style {
    script_style(text).add_modifier(Modifier::BOLD)
}

fn lang_name(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "English",
        Lang::Ru => "Russian",
    }
}

fn top_bar(dir: Direction) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!(
                " {} → {} ",
                dir.from.code().to_uppercase(),
                dir.to.code().to_uppercase()
            ),
            Style::default().fg(CHIP_FG).bg(CHIP_BG),
        ),
        Span::raw("  "),
        Span::styled("online", Style::default().fg(MUTED)),
    ])
}

fn language_tag(lang: Lang) -> Line<'static> {
    Line::from(Span::styled(lang_name(lang), Style::default().fg(MUTED)))
}

fn source_line(source: &str) -> Line<'static> {
    Line::from(Span::styled(source.to_owned(), script_style(source)))
}

fn target_line(lang: Lang, text: &str, style: Style) -> Line<'static> {
    let tag = lang_name(lang);
    let padding = " ".repeat(TARGET_TAG_WIDTH.saturating_sub(tag.width()));
    Line::from(vec![
        Span::styled(format!("{tag}{padding}"), Style::default().fg(MUTED)),
        Span::styled(text.to_owned(), style),
    ])
}

fn alternatives_line(alternatives: &[String], copy_hint: Option<&str>) -> Line<'static> {
    if alternatives.is_empty() {
        return match copy_hint {
            Some(hint) => Line::from(Span::styled(hint.to_owned(), Style::default().fg(MUTED))),
            None => Line::default(),
        };
    }
    let mut spans = vec![Span::styled(
        "Alternatives: ",
        Style::default().fg(ALT_LABEL),
    )];
    for (idx, alt) in alternatives.iter().enumerate() {
        if idx > 0 {
            spans.push(Span::styled(" · ", Style::default().fg(MUTED)));
        }
        spans.push(Span::styled(alt.clone(), Style::default().fg(ACCENT)));
    }
    if let Some(hint) = copy_hint {
        spans.push(Span::styled(
            format!("    {hint}"),
            Style::default().fg(MUTED),
        ));
    }
    Line::from(spans)
}

fn status_line(
    served_by: &str,
    latency: Option<Duration>,
    notice: Option<&CopyNotice>,
) -> Line<'static> {
    let text = match latency {
        Some(elapsed) => format!("● online · {served_by} · {}ms", elapsed.as_millis()),
        None => format!("● online · {served_by}"),
    };
    let mut spans = vec![Span::styled(text, Style::default().fg(STATUS_FG))];
    match notice {
        Some(CopyNotice::Copied) => {
            spans.push(Span::styled(" · Copied!", Style::default().fg(STATUS_FG)));
        }
        Some(CopyNotice::Unavailable(reason)) => {
            spans.push(Span::styled(
                format!(" · Copy failed: {reason}"),
                Style::default().fg(ERROR_FG),
            ));
        }
        None => {}
    }
    Line::from(spans)
}

fn line_to_ansi(line: &Line<'_>) -> String {
    let mut out = String::new();
    for span in &line.spans {
        let styled = span.style.fg.is_some()
            || span.style.bg.is_some()
            || !span.style.add_modifier.is_empty();
        if styled {
            out.push_str(&style_to_ansi(span.style));
        }
        out.push_str(&span.content);
        if styled {
            out.push_str("\x1b[0m");
        }
    }
    out
}

fn style_to_ansi(style: Style) -> String {
    let mut out = String::new();
    if let Some(Color::Rgb(r, g, b)) = style.bg {
        let _ = write!(out, "\x1b[48;2;{r};{g};{b}m");
    }
    if style.add_modifier.contains(Modifier::BOLD) {
        out.push_str("\x1b[1m");
    }
    if style.add_modifier.contains(Modifier::ITALIC) {
        out.push_str("\x1b[3m");
    }
    if let Some(Color::Rgb(r, g, b)) = style.fg {
        let _ = write!(out, "\x1b[38;2;{r};{g};{b}m");
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use async_trait::async_trait;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;
    use crate::lang::Lang;
    use crate::model::{DynTranslator, TranslateError, Translator};

    struct StubTranslator;

    #[async_trait]
    impl Translator for StubTranslator {
        fn name(&self) -> &'static str {
            "Google"
        }

        async fn translate(
            &self,
            _text: &str,
            _from: Lang,
            _to: Lang,
        ) -> Result<Translation, TranslateError> {
            Err(TranslateError::Other("unused in render tests".into()))
        }
    }

    fn stub_backend() -> DynTranslator {
        Arc::new(StubTranslator)
    }

    fn sample_translation(primary: &str, alternatives: &[&str]) -> Translation {
        Translation {
            primary: primary.to_owned(),
            alternatives: alternatives.iter().map(|s| (*s).to_owned()).collect(),
            served_by: "Google",
        }
    }

    fn submit_and_render(source: &str, translation: Translation) -> TestBackend {
        let mut app = App::new(stub_backend());
        for ch in source.chars() {
            app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
        }
        app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.apply_result(Ok(translation));
        app.latency = Some(Duration::from_millis(45));

        let backend = TestBackend::new(72, 9);
        let mut terminal = Terminal::new(backend).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app))
            .expect("draw polished layout");
        terminal.backend().clone()
    }

    fn buffer_lines(backend: &TestBackend) -> Vec<String> {
        let buffer = backend.buffer();
        let width = usize::from(buffer.area.width);
        buffer
            .content()
            .chunks(width)
            .map(|row| {
                let mut line: String = row.iter().map(|cell| cell.symbol()).collect();
                while line.ends_with(' ') {
                    line.pop();
                }
                line
            })
            .collect()
    }

    #[test]
    fn plain_renders_primary_then_alternatives() {
        let translation = sample_translation("Как дела?", &["Как поживаешь?", "Как ты?"]);
        let plain = render_plain(&translation);
        assert_eq!(plain, "Как дела?\nКак поживаешь?\nКак ты?");
        assert!(!plain.contains('\x1b'));
        assert_eq!(render_plain(&sample_translation("Hi", &[])), "Hi");
    }

    #[test]
    fn script_style_detects_cyrillic() {
        assert_eq!(script_style("Как дела?").fg, Some(CYRILLIC_FG));
        assert_eq!(script_style("Hello, Привет").fg, Some(CYRILLIC_FG));
    }

    #[test]
    fn script_style_detects_latin() {
        assert_eq!(script_style("How are you?").fg, Some(LATIN_FG));
        assert_eq!(script_style("").fg, Some(LATIN_FG));
        assert_ne!(script_style("Привет").fg, script_style("Hello").fg);
    }

    #[test]
    fn renders_the_english_to_russian_layout() {
        let backend = submit_and_render(
            "How are you?",
            sample_translation("Как дела?", &["Как поживаешь?", "Как ты?"]),
        );
        assert_eq!(
            buffer_lines(&backend),
            [
                " EN → RU   online",
                "",
                "English",
                "How are you?",
                "",
                "Russian  Как дела?",
                "",
                "Alternatives: Как поживаешь? · Как ты?    Copy (Ctrl+Y)",
                "● online · Google · 45ms",
            ]
        );
    }

    #[test]
    fn renders_the_russian_to_english_layout() {
        let backend = submit_and_render(
            "Как дела?",
            sample_translation("How are you?", &["How are you doing?", "How do you do?"]),
        );
        assert_eq!(
            buffer_lines(&backend),
            [
                " RU → EN   online",
                "",
                "Russian",
                "Как дела?",
                "",
                "English  How are you?",
                "",
                "Alternatives: How are you doing? · How do you do?    Copy (Ctrl+Y)",
                "● online · Google · 45ms",
            ]
        );
    }

    #[test]
    fn status_line_shows_copy_feedback_and_yank_hint() {
        let mut app = App::new(stub_backend());
        app.handle_key(KeyEvent::new(KeyCode::Char('H'), KeyModifiers::NONE));
        app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.apply_result(Ok(sample_translation("Привет", &[])));
        app.copy_notice = Some(CopyNotice::Copied);

        let terminal_backend = TestBackend::new(72, 9);
        let mut terminal = Terminal::new(terminal_backend).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app))
            .expect("draw with copy feedback");
        let lines = buffer_lines(terminal.backend());
        assert_eq!(lines[7], "Copy (Ctrl+Y)");
        assert_eq!(lines[8], "● online · Google · Copied!");

        app.copy_notice = Some(CopyNotice::Unavailable("no display".to_owned()));
        terminal
            .draw(|frame| render(frame, &app))
            .expect("draw with copy failure");
        assert_eq!(
            buffer_lines(terminal.backend())[8],
            "● online · Google · Copy failed: no display"
        );
    }

    #[test]
    fn highlights_cyrillic_and_latin_differently() {
        assert_ne!(CYRILLIC_FG, LATIN_FG);
        assert_ne!(CYRILLIC_FG, ACCENT);
        assert_ne!(LATIN_FG, ACCENT);

        let en_ru = submit_and_render("How are you?", sample_translation("Как дела?", &[]));
        let buffer = en_ru.buffer();
        let latin_cell = buffer.cell((1, 3)).expect("latin source cell");
        let cyrillic_cell = buffer.cell((10, 5)).expect("cyrillic target cell");
        assert_eq!(latin_cell.fg, LATIN_FG);
        assert_eq!(cyrillic_cell.fg, CYRILLIC_FG);
        assert!(cyrillic_cell.modifier.contains(Modifier::BOLD));
        assert_ne!(latin_cell.fg, cyrillic_cell.fg);

        let ru_en = submit_and_render("Как дела?", sample_translation("How are you?", &[]));
        let ru_buffer = ru_en.buffer();
        let cyrillic_source = ru_buffer.cell((1, 3)).expect("cyrillic source cell");
        let latin_target = ru_buffer.cell((10, 5)).expect("latin target cell");
        assert_eq!(cyrillic_source.fg, CYRILLIC_FG);
        assert_eq!(latin_target.fg, LATIN_FG);
        assert!(latin_target.modifier.contains(Modifier::BOLD));
        assert_ne!(cyrillic_source.fg, latin_target.fg);
        assert_eq!(TARGET_TAG_WIDTH, "Russian  ".width());
    }

    #[test]
    fn colored_output_uses_ansi_and_mirrors_the_layout() {
        let en_ru = Direction {
            from: Lang::En,
            to: Lang::Ru,
        };
        let cyrillic_primary = render_colored(
            "How are you?",
            &sample_translation("Как дела?", &["Как ты?"]),
            en_ru,
            Some(Duration::from_millis(12)),
        );
        assert!(
            cyrillic_primary
                .contains("\x1b[48;2;31;111;235m\x1b[38;2;255;255;255m EN → RU \x1b[0m")
        );
        assert!(cyrillic_primary.contains("\x1b[38;2;230;237;243mHow are you?\x1b[0m"));
        assert!(cyrillic_primary.contains("\x1b[1m\x1b[38;2;165;214;255mКак дела?\x1b[0m"));
        assert!(cyrillic_primary.contains("● online · Google · 12ms"));
        assert!(cyrillic_primary.contains("Copy (--copy)"));
        assert!(!cyrillic_primary.contains("Copy (Ctrl+Y)"));

        let latin_primary = render_colored(
            "Как дела?",
            &sample_translation("How are you?", &[]),
            en_ru.flipped(),
            None,
        );
        assert!(latin_primary.contains("\x1b[38;2;165;214;255mКак дела?\x1b[0m"));
        assert!(latin_primary.contains("\x1b[1m\x1b[38;2;230;237;243mHow are you?\x1b[0m"));
        assert!(!latin_primary.contains("\x1b[1m\x1b[38;2;165;214;255mHow are you?\x1b[0m"));
    }
}
