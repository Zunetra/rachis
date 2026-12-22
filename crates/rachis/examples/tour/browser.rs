//! The crate browser: the sidebar on the left, with the seven crates grouped and
//! numbered, and the selected crate's page on the right, with headings, code and
//! paging. `?` opens the paged help, and quitting asks first.

use std::cell::Cell;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Padding, Paragraph};

use super::crates::{CRATES, CrateInfo};
use super::keys::{self, Action, BINDINGS};
use super::paging::paginate;
use super::palette::Palette;

/// Width of the sidebar, border included.
pub const LIST_WIDTH: u16 = 30;
/// Bindings shown on one page of help.
pub const HELP_PER_PAGE: usize = 6;

/// Which pane the arrow keys act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// Up and down choose the crate.
    List,
    /// Up and down turn the pages of the detail.
    Detail,
}

/// Whether the tour carries on or quits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Keep going.
    Continue,
    /// Leave the tour.
    Quit,
}

/// The browser's state.
pub struct Browser {
    selected: usize,
    pane: Pane,
    /// The detail page, counting from 1. Rendering clamps it to the pages that exist.
    detail_page: Cell<usize>,
    /// The help page open, counting from 1, or `None` when help is closed.
    help: Option<usize>,
    /// The quit box, while it is open: 0 for Cancel, 1 for Quit. Cancel starts selected,
    /// so a stray Esc never quits.
    quit_box: Option<usize>,
    palette: Palette,
    version: &'static str,
}

impl Browser {
    /// A browser on the first crate, with the list focused.
    pub fn new(palette: Palette) -> Self {
        Self {
            selected: 0,
            pane: Pane::List,
            detail_page: Cell::new(1),
            help: None,
            quit_box: None,
            palette,
            version: env!("CARGO_PKG_VERSION"),
        }
    }

    /// The crate currently selected.
    pub fn selected(&self) -> &'static CrateInfo {
        &CRATES[self.selected]
    }

    /// Handles a key press with its modifiers. Ctrl+C acts like Esc: it asks before
    /// quitting, and cancels when the box is already open.
    pub fn handle_key(&mut self, key: KeyEvent) -> Flow {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return self.handle(KeyCode::Esc);
        }
        self.handle(key.code)
    }

    /// Handles one key press and says whether the tour carries on.
    pub fn handle(&mut self, code: KeyCode) -> Flow {
        if let Some(selected) = self.quit_box {
            return self.handle_quit_box(code, selected);
        }
        let Some(action) = keys::action_for(code) else {
            return Flow::Continue;
        };
        if self.help.is_some() {
            return self.handle_help(action);
        }
        match action {
            Action::Quit => self.quit_box = Some(0),
            Action::Help => self.help = Some(1),
            Action::SwitchPane => {
                self.pane = match self.pane {
                    Pane::List => Pane::Detail,
                    Pane::Detail => Pane::List,
                }
            }
            Action::Next => match self.pane {
                Pane::List => self.select(self.selected + 1),
                Pane::Detail => self.turn_page(1),
            },
            Action::Previous => match self.pane {
                Pane::List => self.select(self.selected + CRATES.len() - 1),
                Pane::Detail => self.turn_page(-1),
            },
            Action::PageNext => self.turn_page(1),
            Action::PagePrevious => self.turn_page(-1),
            Action::First => self.select(0),
            Action::Last => self.select(CRATES.len() - 1),
            Action::Jump => {
                if let Some(index) = keys::digit_index(code) {
                    self.select(index);
                }
            }
        }
        Flow::Continue
    }

    /// Keys while the quit box is open. Esc and `c` cancel, `q` confirms, Enter picks
    /// the selected button, and the arrows and Tab move between them.
    fn handle_quit_box(&mut self, code: KeyCode, selected: usize) -> Flow {
        match code {
            KeyCode::Esc | KeyCode::Char('c') => self.quit_box = None,
            KeyCode::Char('q') => return Flow::Quit,
            KeyCode::Enter if selected == 1 => return Flow::Quit,
            KeyCode::Enter => self.quit_box = None,
            KeyCode::Left | KeyCode::Right | KeyCode::Up | KeyCode::Down | KeyCode::Tab | KeyCode::BackTab => {
                self.quit_box = Some(1 - selected);
            }
            _ => {}
        }
        Flow::Continue
    }

    fn handle_help(&mut self, action: Action) -> Flow {
        let pages = help_pages();
        let page = self.help.unwrap_or(1);
        match action {
            Action::Quit | Action::Help => self.help = None,
            Action::Next | Action::PageNext => self.help = Some((page + 1).min(pages)),
            Action::Previous | Action::PagePrevious => self.help = Some(page.saturating_sub(1).max(1)),
            _ => {}
        }
        Flow::Continue
    }

    fn select(&mut self, index: usize) {
        self.selected = index % CRATES.len();
        self.detail_page.set(1);
    }

    fn turn_page(&self, by: isize) {
        let next = self.detail_page.get() as isize + by;
        self.detail_page.set(next.max(1) as usize);
    }

    /// Draws the browser into the whole frame, then any popup over it.
    pub fn render(&self, frame: &mut Frame) {
        let area = frame.area();
        let [title, body, footer] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0), Constraint::Length(1)]).areas(area);
        let [list, detail] = Layout::horizontal([Constraint::Length(LIST_WIDTH), Constraint::Min(0)]).areas(body);
        let p = self.palette;

        frame.render_widget(
            Line::from(vec![
                Span::styled(" rachis ", Style::new().fg(p.accent).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{} · {} crates", self.version, CRATES.len()), Style::new().fg(p.muted)),
            ]),
            title,
        );
        self.render_list(frame, list);
        self.render_detail(frame, detail);
        frame.render_widget(
            Line::styled(
                " 1-7 jump · ↑ ↓ select · Tab switch pane · PgUp PgDn page · ? help · q quit",
                Style::new().fg(p.muted),
            ),
            footer,
        );

        if self.help.is_some() || self.quit_box.is_some() {
            dim(frame.buffer_mut(), area, p.backdrop);
        }
        if let Some(page) = self.help {
            self.render_help(frame, area, page);
        }
        if let Some(selected) = self.quit_box {
            self.render_quit_box(frame, area, selected);
        }
    }

    /// Column of the sidebar's right border, where the intro's spine settles.
    pub fn spine_column(area: Rect) -> u16 {
        area.x + LIST_WIDTH - 1
    }

    fn render_list(&self, frame: &mut Frame, area: Rect) {
        let p = self.palette;
        let focus = if self.pane == Pane::List { p.accent } else { p.muted };
        let block =
            Block::bordered().title(" Crates ").border_style(Style::new().fg(focus)).padding(Padding::horizontal(1));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let width = usize::from(inner.width);
        let mut lines: Vec<Line> = Vec::new();
        let mut section = "";
        for (index, info) in CRATES.iter().enumerate() {
            if info.section != section {
                if !lines.is_empty() {
                    lines.push(Line::default());
                }
                lines.push(Line::styled(
                    info.section.to_uppercase(),
                    Style::new().fg(p.muted).add_modifier(Modifier::BOLD),
                ));
                section = info.section;
            }
            lines.push(self.sidebar_row(index, info.name, width));
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }

    /// One sidebar row: a marker, the number that the digit key jumps to, and the name.
    /// The selected row has a background and a bar, so it reads as active.
    fn sidebar_row(&self, index: usize, name: &str, width: usize) -> Line<'static> {
        let p = self.palette;
        let number = index + 1;
        let used = 5 + name.chars().count();
        let fill = " ".repeat(width.saturating_sub(used));
        if index == self.selected {
            Line::from(vec![
                Span::styled("▍", Style::new().fg(p.accent).bg(p.active_bg)),
                Span::styled(format!(" {number}  "), Style::new().fg(p.accent).bg(p.active_bg)),
                Span::styled(
                    format!("{name}{fill}"),
                    Style::new().fg(p.ink).bg(p.active_bg).add_modifier(Modifier::BOLD),
                ),
            ])
        } else {
            Line::from(vec![
                Span::raw(" "),
                Span::styled(format!("{number}"), Style::new().fg(p.muted)),
                Span::styled(format!("  {name}{fill}"), Style::new().fg(p.ink)),
            ])
        }
    }

    fn render_detail(&self, frame: &mut Frame, area: Rect) {
        let p = self.palette;
        let focus = if self.pane == Pane::Detail { p.accent } else { p.muted };
        let block =
            Block::bordered().title(" Details ").border_style(Style::new().fg(focus)).padding(Padding::horizontal(1));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let [content, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);
        let lines = detail_lines(self.selected(), usize::from(inner.width), p);
        let page = paginate(&lines, self.detail_page.get(), usize::from(content.height.max(1)));
        self.detail_page.set(page.page);
        frame.render_widget(Paragraph::new(page.lines.to_vec()), content);
        if page.pages > 1 {
            frame.render_widget(Line::styled(page.summary(), Style::new().fg(p.muted)), footer);
        }
    }

    fn render_quit_box(&self, frame: &mut Frame, area: Rect, selected: usize) {
        let p = self.palette;
        let popup = centred(area, 48, 9);
        frame.render_widget(Clear, popup);
        let block = Block::bordered()
            .title(" Quit the tour? ")
            .border_style(Style::new().fg(p.accent))
            .style(Style::new().bg(p.surface))
            .padding(Padding::uniform(1));
        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        let mut lines: Vec<Line> = wrap(
            &["Nothing is saved. Start the tour again any time with `cargo tour`.".to_string()],
            usize::from(inner.width),
        )
        .into_iter()
        .map(|text| Line::styled(text, Style::new().fg(p.ink)))
        .collect();
        lines.push(Line::default());
        lines.push(Line::from(vec![
            button(" Cancel (c) ", selected == 0, p),
            Span::raw("   "),
            button(" Quit (q) ", selected == 1, p),
        ]));
        lines.push(Line::default());
        lines.push(Line::styled("Enter picks · Esc cancels", Style::new().fg(p.muted)));
        frame.render_widget(Paragraph::new(lines).style(Style::new().bg(p.surface)), inner);
    }

    fn render_help(&self, frame: &mut Frame, area: Rect, page: usize) {
        let p = self.palette;
        let popup = centred(area, 64, 14);
        frame.render_widget(Clear, popup);
        let pages = help_pages();
        let block = Block::bordered()
            .title(format!(" Help · page {} of {} ", page.min(pages), pages))
            .border_style(Style::new().fg(p.accent))
            .style(Style::new().bg(p.surface))
            .padding(Padding::uniform(1));
        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        let all = BINDINGS.iter().map(|binding| (binding.label, binding.description)).collect::<Vec<_>>();
        let rows = paginate(&all, page, HELP_PER_PAGE);
        let mut lines: Vec<Line> = rows
            .lines
            .iter()
            .map(|(label, description)| {
                Line::from(vec![
                    Span::styled(format!("{label:<12}"), Style::new().fg(p.accent).add_modifier(Modifier::BOLD)),
                    Span::styled(format!(" {description}"), Style::new().fg(p.ink)),
                ])
            })
            .collect();
        lines.push(Line::default());
        lines.push(Line::styled("PgDn next page · PgUp previous · ? or q close", Style::new().fg(p.muted)));
        frame.render_widget(Paragraph::new(lines).style(Style::new().bg(p.surface)), inner);
    }
}

/// Fades everything in `area` to the backdrop colour, so a popup stands out from the page.
fn dim(buffer: &mut Buffer, area: Rect, backdrop: Color) {
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            if let Some(cell) = buffer.cell_mut(Position::new(x, y)) {
                cell.set_style(Style::new().fg(backdrop));
            }
        }
    }
}

/// A button in a popup. The selected one is filled with the accent colour.
fn button(label: &str, selected: bool, p: Palette) -> Span<'static> {
    let style = if selected {
        Style::new().fg(p.on_accent).bg(p.accent).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(p.ink).bg(p.active_bg)
    };
    Span::styled(label.to_string(), style)
}

/// Number of help pages.
pub fn help_pages() -> usize {
    BINDINGS.len().div_ceil(HELP_PER_PAGE).max(1)
}

/// The lines of a crate's page, styled, wrapped to `width`. Prose wraps; code is
/// kept whole and split only where it must be, so every line fits the pane.
pub fn detail_lines(info: &CrateInfo, width: usize, p: Palette) -> Vec<Line<'static>> {
    let width = width.max(20);
    let ink = Style::new().fg(p.ink);
    let muted = Style::new().fg(p.muted);
    let accent = Style::new().fg(p.accent).add_modifier(Modifier::BOLD);
    let mut out: Vec<Line<'static>> = Vec::new();

    out.push(Line::styled(info.name.to_string(), accent));
    push_prose(&mut out, info.summary, width, ink);
    out.push(Line::default());

    push_heading(&mut out, "About", p);
    push_prose(&mut out, info.about, width, ink);
    out.push(Line::default());

    push_heading(&mut out, "Use it when", p);
    push_prose(&mut out, info.use_when, width, ink);
    out.push(Line::default());

    push_heading(&mut out, "Start with", p);
    push_prose(&mut out, info.snippet_title, width, muted);
    out.push(Line::default());
    for code in info.snippet.lines() {
        for row in chunk(code, width) {
            let fill = " ".repeat(width.saturating_sub(row.chars().count()));
            out.push(Line::styled(format!("{row}{fill}"), Style::new().fg(p.ink).bg(p.code_bg)));
        }
    }
    out.push(Line::default());

    push_heading(&mut out, "Features", p);
    let name_width = info.features.iter().map(|(name, _)| name.chars().count()).max().unwrap_or(0) + 2;
    for (feature, what) in info.features {
        let rows = wrap(&[what.to_string()], width.saturating_sub(name_width).max(10));
        for (index, text) in rows.into_iter().enumerate() {
            if index == 0 {
                out.push(Line::from(vec![
                    Span::styled(format!("{feature:<name_width$}"), accent),
                    Span::styled(text, ink),
                ]));
            } else {
                out.push(Line::from(vec![Span::raw(" ".repeat(name_width)), Span::styled(text, ink)]));
            }
        }
    }
    out.push(Line::default());

    push_heading(&mut out, "Builds on", p);
    let builds_on = if info.depends_on.is_empty() {
        "Nothing else in rachis. It stands alone.".to_string()
    } else {
        info.depends_on.join(", ")
    };
    push_prose(&mut out, &builds_on, width, ink);
    out.push(Line::default());

    push_heading(&mut out, "Links", p);
    out.push(Line::from(vec![
        Span::styled("Guide   ", muted),
        Span::styled(format!("https://docs.rs/{}", info.name), ink),
    ]));
    out.push(Line::from(vec![
        Span::styled("Source  ", muted),
        Span::styled(format!("crates/{}/README.md", info.name), ink),
    ]));
    out
}

/// A heading in the accent colour, with an underline the same length as the title.
fn push_heading(out: &mut Vec<Line<'static>>, title: &str, p: Palette) {
    out.push(Line::styled(title.to_string(), Style::new().fg(p.accent).add_modifier(Modifier::BOLD)));
    out.push(Line::styled("─".repeat(title.chars().count()), Style::new().fg(p.muted)));
}

fn push_prose(out: &mut Vec<Line<'static>>, text: &str, width: usize, style: Style) {
    for row in wrap(&[text.to_string()], width) {
        out.push(Line::styled(row, style));
    }
}

/// Splits a line into rows of at most `width` characters.
fn chunk(text: &str, width: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars.chunks(width.max(1)).map(|c| c.iter().collect()).collect()
}

/// Word-wraps each line to `width` columns. A word longer than the width is cut.
pub fn wrap(lines: &[String], width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in line.split_whitespace() {
            let mut word = word.to_string();
            while word.chars().count() > width {
                let head: String = word.chars().take(width).collect();
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
                out.push(head);
                word = word.chars().skip(width).collect();
            }
            let needed = if current.is_empty() {
                word.chars().count()
            } else {
                current.chars().count() + 1 + word.chars().count()
            };
            if needed > width {
                out.push(std::mem::take(&mut current));
                current = word;
            } else if current.is_empty() {
                current = word;
            } else {
                current.push(' ');
                current.push_str(&word);
            }
        }
        if !current.is_empty() {
            out.push(current);
        }
    }
    out
}

fn centred(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(area.x + (area.width - width) / 2, area.y + (area.height - height) / 2, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::super::palette::Mode;

    fn browser() -> Browser {
        Browser::new(Palette::new(Mode::Dark, true))
    }

    /// The whole screen as text, one row per line.
    fn screen(terminal: &Terminal<TestBackend>) -> String {
        let buffer = terminal.backend().buffer();
        (0..buffer.area.height)
            .map(|y| (0..buffer.area.width).map(|x| buffer[(x, y)].symbol().to_string()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn arrows_select_and_wrap_around() {
        let mut b = browser();
        b.handle(KeyCode::Up);
        assert_eq!(b.selected().name, "rachis-providers", "up from the first wraps to the last");
        b.handle(KeyCode::Down);
        assert_eq!(b.selected().name, "rachis");
    }

    #[test]
    fn digits_jump_to_a_crate() {
        let mut b = browser();
        b.handle(KeyCode::Char('4'));
        assert_eq!(b.selected().name, "rachis-crypto");
    }

    #[test]
    fn tab_moves_focus_and_arrows_then_page_the_detail() {
        let mut b = browser();
        b.handle(KeyCode::Tab);
        assert_eq!(b.pane, Pane::Detail);
        b.handle(KeyCode::Down);
        assert_eq!(b.selected().name, "rachis", "the list does not move while the detail has focus");
        assert_eq!(b.detail_page.get(), 2);
    }

    #[test]
    fn changing_crate_returns_the_detail_to_its_first_page() {
        let mut b = browser();
        b.handle(KeyCode::PageDown);
        b.handle(KeyCode::Char('2'));
        assert_eq!(b.detail_page.get(), 1);
    }

    #[test]
    fn help_opens_pages_and_closes() {
        let mut b = browser();
        b.handle(KeyCode::Char('?'));
        assert_eq!(b.help, Some(1));
        b.handle(KeyCode::PageDown);
        assert_eq!(b.help, Some(2));
        b.handle(KeyCode::Esc);
        assert_eq!(b.help, None);
    }

    #[test]
    fn q_in_help_closes_help_and_does_not_quit() {
        let mut b = browser();
        b.handle(KeyCode::Char('?'));
        assert_eq!(b.handle(KeyCode::Char('q')), Flow::Continue);
        assert_eq!(b.help, None);
        assert_eq!(b.quit_box, None);
    }

    #[test]
    fn esc_asks_first_and_cancel_is_the_default() {
        let mut b = browser();
        assert_eq!(b.handle(KeyCode::Esc), Flow::Continue);
        assert_eq!(b.quit_box, Some(0), "the box opens on Cancel");
        assert_eq!(b.handle(KeyCode::Enter), Flow::Continue, "Enter on Cancel does not quit");
        assert_eq!(b.quit_box, None);
    }

    #[test]
    fn q_then_q_confirms_quit() {
        let mut b = browser();
        assert_eq!(b.handle(KeyCode::Char('q')), Flow::Continue);
        assert_eq!(b.handle(KeyCode::Char('q')), Flow::Quit);
    }

    #[test]
    fn arrows_pick_quit_and_enter_confirms() {
        let mut b = browser();
        b.handle(KeyCode::Esc);
        b.handle(KeyCode::Right);
        assert_eq!(b.handle(KeyCode::Enter), Flow::Quit);
    }

    #[test]
    fn c_or_esc_cancels_the_box() {
        let mut b = browser();
        b.handle(KeyCode::Esc);
        assert_eq!(b.handle(KeyCode::Char('c')), Flow::Continue);
        assert_eq!(b.quit_box, None);
        b.handle(KeyCode::Esc);
        assert_eq!(b.handle(KeyCode::Esc), Flow::Continue);
        assert_eq!(b.quit_box, None);
    }

    #[test]
    fn ctrl_c_asks_like_esc() {
        let mut b = browser();
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(b.handle_key(ctrl_c), Flow::Continue);
        assert_eq!(b.quit_box, Some(0));
        assert_eq!(b.handle_key(ctrl_c), Flow::Continue, "a second Ctrl+C cancels");
        assert_eq!(b.quit_box, None);
    }

    #[test]
    fn help_has_more_than_one_page_of_bindings() {
        assert!(help_pages() >= 2, "the help page is paginated");
    }

    #[test]
    fn wrap_keeps_words_whole_and_cuts_long_ones() {
        let wrapped = wrap(&["one two three".to_string()], 7);
        assert_eq!(wrapped, vec!["one two", "three"]);
        let cut = wrap(&["abcdefghij".to_string()], 4);
        assert_eq!(cut, vec!["abcd", "efgh", "ij"]);
        assert!(wrap(&[], 10).is_empty());
    }

    #[test]
    fn every_detail_line_fits_the_pane() {
        let p = Palette::new(Mode::Dark, true);
        for info in &CRATES {
            for line in detail_lines(info, 70, p) {
                assert!(line.width() <= 70, "{}: {:?} is too wide", info.name, line.to_string());
            }
        }
    }

    #[test]
    fn every_crate_page_is_substantial() {
        let p = Palette::new(Mode::Dark, true);
        for info in &CRATES {
            let lines = detail_lines(info, 70, p);
            assert!(lines.len() >= 30, "{} has only {} lines", info.name, lines.len());
        }
    }

    #[test]
    fn renders_the_sidebar_sections_and_numbers() {
        let mut terminal = Terminal::new(TestBackend::new(110, 30)).expect("test terminal");
        terminal.draw(|frame| browser().render(frame)).expect("draw");
        let text = screen(&terminal);
        assert!(text.contains("SECURITY"), "sections are labelled");
        assert!(text.contains("1  rachis"), "the selected crate is numbered");
        assert!(text.contains("7  rachis-providers"));
    }

    #[test]
    fn renders_the_selected_crate_page() {
        let mut terminal = Terminal::new(TestBackend::new(110, 30)).expect("test terminal");
        terminal.draw(|frame| browser().render(frame)).expect("draw");
        let text = screen(&terminal);
        assert!(text.contains("About"), "headings are shown");
        assert!(text.contains("Start with"));
    }

    #[test]
    fn quit_box_dims_the_page_behind_it() {
        let mut terminal = Terminal::new(TestBackend::new(110, 30)).expect("test terminal");
        let mut b = browser();
        b.handle(KeyCode::Esc);
        terminal.draw(|frame| b.render(frame)).expect("draw");
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(0, 29)].fg, b.palette.backdrop, "the footer row is faded");
    }

    #[test]
    fn renders_the_help_page_over_the_browser() {
        let mut terminal = Terminal::new(TestBackend::new(110, 30)).expect("test terminal");
        let mut b = browser();
        b.handle(KeyCode::Char('?'));
        terminal.draw(|frame| b.render(frame)).expect("draw");
        assert!(screen(&terminal).contains("Help · page 1 of"));
    }
}
