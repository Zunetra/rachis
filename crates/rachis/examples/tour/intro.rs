//! The opening scene. The name comes first, then a rachis: the spine every grain
//! hangs from. The spine draws itself from the top, and each crate hangs from it
//! on a node, alternating sides. Every frame is a pure function of the elapsed
//! time, so a test can ask for any moment without waiting for it.

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};

use super::palette::Palette;

/// How long one frame stays on screen.
pub const FRAME: Duration = Duration::from_millis(33);

const NAME_REVEAL: Duration = Duration::from_millis(1_000);
const GROW: Duration = Duration::from_millis(1_500);
const FIRST_GRAIN: Duration = Duration::from_millis(1_500);
const GRAIN_STEP: Duration = Duration::from_millis(450);
const GRAIN_SLIDE: Duration = Duration::from_millis(350);
const TAGLINE_DELAY: Duration = Duration::from_millis(4_600);
const TAGLINE_TYPE: Duration = Duration::from_millis(1_000);
const PROMPT_DELAY: Duration = Duration::from_millis(5_000);
const BLINK: Duration = Duration::from_millis(800);

/// The name, as the README and the crate names write it.
pub const NAME: &str = "rachis";
/// The tagline, the same line the README puts under the name.
pub const TAGLINE: &str = "The shared backbone for Rust web backends.";
/// The prompt that ends the intro.
pub const PROMPT: &str = "Press any key to continue";

/// Rows of the wordmark.
const NAME_ROWS: u16 = 3;
/// Blank rows between the wordmark and the spine.
const NAME_GAP: u16 = 1;

/// Letterforms for the wordmark: three rows each, drawn with box characters.
/// `i` is one column wide, the rest are three.
const LETTERS: [(char, [&str; 3]); 6] = [
    ('r', ["╭─╮", "│  ", "╵  "]),
    ('a', ["╭─╮", "╭─┤", "╰─╯"]),
    ('c', ["╭─╴", "│  ", "╰─╴"]),
    ('h', ["╷  ", "├─╮", "╵ ╵"]),
    ('i', ["╻", "┃", "╹"]),
    ('s', ["╭─╴", "╰─╮", "╶─╯"]),
];

/// Columns the scene takes, from its left edge to its right.
pub const WIDTH: u16 = 56;
/// Rows the scene takes: the wordmark, the gap, the spine, the tagline and the prompt.
pub const HEIGHT: u16 = NAME_ROWS + NAME_GAP + 15 + 1 + 1 + 2;

/// Spine rows for `crates` grains: one node per grain, with a gap between.
pub fn spine_rows(crates: usize) -> u16 {
    (crates as u16) * 2 + 1
}

/// One crate hanging from the spine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grain {
    /// Which crate, counting from 0 in the order of `CRATES`.
    pub index: usize,
    /// Row below the top of the spine where its node sits.
    pub row: u16,
    /// True when it hangs to the right of the spine.
    pub right: bool,
    /// How far it has slid out from the spine, 0 to 1.
    pub slide: f64,
}

/// What is on screen at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// How many columns of the wordmark have been revealed.
    pub name_columns: usize,
    /// How many spine rows have grown so far.
    pub spine_grown: u16,
    /// The grains that have started to hang.
    pub grains: Vec<Grain>,
    /// How many characters of the tagline are typed.
    pub tagline_chars: usize,
    /// True when the prompt should show, and blink.
    pub prompt_lit: bool,
}

/// The wordmark's width in columns.
pub fn name_width() -> usize {
    let letters: usize = NAME.chars().map(|c| letter(c).map_or(1, |rows| rows[0].chars().count())).sum();
    letters + NAME.chars().count() - 1
}

/// The letterform for `c`, if the wordmark has one.
fn letter(c: char) -> Option<&'static [&'static str; 3]> {
    LETTERS.iter().find(|(letter, _)| *letter == c).map(|(_, rows)| rows)
}

/// One row of the wordmark, with letters separated by a single column.
fn name_row(row: usize) -> String {
    NAME.chars().map(|c| letter(c).map_or(" ".to_string(), |rows| rows[row].to_string())).collect::<Vec<_>>().join(" ")
}

/// The scene at `elapsed` for a workspace with `crates` crates.
pub fn scene_at(elapsed: Duration, crates: usize) -> Scene {
    let spine = spine_rows(crates);
    let grown = (ease_out(progress(elapsed, Duration::ZERO, GROW)) * f64::from(spine)).round() as u16;

    let grains = (0..crates)
        .filter_map(|index| {
            let start = FIRST_GRAIN + GRAIN_STEP * index as u32;
            if elapsed < start {
                return None;
            }
            Some(Grain {
                index,
                row: (index as u16) * 2 + 1,
                right: index % 2 == 0,
                slide: ease_out(progress(elapsed, start, GRAIN_SLIDE)),
            })
        })
        .collect();

    let typed = share_of(TAGLINE.chars().count(), progress(elapsed, TAGLINE_DELAY, TAGLINE_TYPE));

    Scene {
        name_columns: share_of(name_width(), ease_out(progress(elapsed, Duration::ZERO, NAME_REVEAL))),
        spine_grown: grown,
        grains,
        tagline_chars: typed,
        prompt_lit: elapsed >= PROMPT_DELAY && blink_on(elapsed),
    }
}

/// Draws the scene at `elapsed` into `area`, centred.
pub fn draw(buffer: &mut Buffer, area: Rect, elapsed: Duration, crates: &[&str], palette: Palette) {
    let scene = scene_at(elapsed, crates.len());
    let left = area.x + area.width.saturating_sub(WIDTH) / 2;
    let top = area.y + area.height.saturating_sub(HEIGHT) / 2;
    let spine_top = top + NAME_ROWS + NAME_GAP;
    let spine_x = left + WIDTH / 2;
    let ink = Style::new().fg(palette.ink);
    let accent = Style::new().fg(palette.accent).add_modifier(Modifier::BOLD);
    let grain_style = Style::new().fg(palette.grain_text).bg(palette.grain_fill);

    let mut canvas = Canvas { buffer, area };
    let name_left = i32::from(left) + (i32::from(WIDTH) - name_width() as i32) / 2;
    for row in 0..NAME_ROWS as usize {
        let shown: String = name_row(row).chars().take(scene.name_columns).collect();
        canvas.text(name_left, i32::from(top) + row as i32, &shown, accent);
    }

    for row in 0..scene.spine_grown {
        canvas.put(i32::from(spine_x), i32::from(spine_top + row), '┃', ink);
    }
    for grain in &scene.grains {
        let label = crates[grain.index];
        let y = i32::from(spine_top + grain.row);
        canvas.put(i32::from(spine_x), y, '●', accent);
        let width = label.chars().count() as i32;
        let (x, connector) = if grain.right {
            let x = lerp(f64::from(spine_x) + 2.0, f64::from(spine_x) + 3.0, grain.slide);
            (x.round() as i32, i32::from(spine_x) + 1)
        } else {
            let end = f64::from(spine_x) - 3.0 - width as f64;
            let x = lerp(f64::from(spine_x) - 2.0 - width as f64, end, grain.slide);
            (x.round() as i32, i32::from(spine_x) - 1)
        };
        let (from, to) = if grain.right { (connector, x - 1) } else { (x + width, connector) };
        for column in from..=to {
            canvas.put(column, y, '─', ink);
        }
        canvas.text(x, y, label, grain_style);
    }

    if scene.tagline_chars > 0 {
        let shown: String = TAGLINE.chars().take(scene.tagline_chars).collect();
        let tagline_row = i32::from(spine_top) + i32::from(spine_rows(crates.len())) + 1;
        let tagline_left = i32::from(left) + (i32::from(WIDTH) - TAGLINE.chars().count() as i32) / 2;
        canvas.text(tagline_left, tagline_row, &shown, ink);
    }

    if scene.prompt_lit {
        let prompt_row = i32::from(top) + i32::from(HEIGHT) - 1;
        let prompt_left = i32::from(left) + (i32::from(WIDTH) - PROMPT.chars().count() as i32) / 2;
        canvas.text(prompt_left, prompt_row, PROMPT, Style::new().fg(palette.muted));
    }
}

/// How far a morph from the intro into the browser has got, 0 to 1.
pub fn morph_share(since: Duration) -> f64 {
    ease_out(progress(since, Duration::ZERO, MORPH))
}

/// The browser morph: the spine slides from the centre to `to_column`.
pub const MORPH: Duration = Duration::from_millis(700);

/// Draws the spine part of the morph, sliding it to `to_column` at `share` (0 to 1).
pub fn draw_morph(buffer: &mut Buffer, area: Rect, share: f64, to_column: u16, palette: Palette) {
    let from = f64::from(area.x + area.width / 2);
    let x = lerp(from, f64::from(to_column), share).round() as i32;
    let mut canvas = Canvas { buffer, area };
    for y in area.y..area.y + area.height {
        canvas.put(x, i32::from(y), '┃', Style::new().fg(palette.ink));
    }
}

fn blink_on(elapsed: Duration) -> bool {
    let since = elapsed.saturating_sub(PROMPT_DELAY);
    (since.as_millis() / BLINK.as_millis()).is_multiple_of(2)
}

/// A value from `from` to `to` by `share`, where `share` is 0 to 1.
fn lerp(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

/// How far through a step the intro is, from 0 before it starts to 1 once it has ended.
fn progress(elapsed: Duration, delay: Duration, length: Duration) -> f64 {
    let into = elapsed.saturating_sub(delay).as_secs_f64();
    (into / length.as_secs_f64()).clamp(0.0, 1.0)
}

/// A fast start and a gentle landing.
fn ease_out(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn share_of(count: usize, share: f64) -> usize {
    (count as f64 * share).round() as usize
}

/// Writes into a buffer, ignoring anything outside its area.
struct Canvas<'b> {
    buffer: &'b mut Buffer,
    area: Rect,
}

impl Canvas<'_> {
    fn put(&mut self, x: i32, y: i32, symbol: char, style: Style) {
        let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
            return;
        };
        if !self.area.contains(Position::new(x, y)) {
            return;
        }
        if let Some(cell) = self.buffer.cell_mut(Position::new(x, y)) {
            cell.set_char(symbol).set_style(style);
        }
    }

    fn text(&mut self, left: i32, y: i32, text: &str, style: Style) {
        for (column, symbol) in text.chars().enumerate() {
            if symbol != ' ' {
                self.put(left + column as i32, y, symbol, style);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CRATES: [&str; 7] =
        ["rachis", "rachis-api", "rachis-http", "rachis-crypto", "rachis-ratelimit", "rachis-pg", "rachis-providers"];

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn wordmark_has_a_letter_for_every_character_of_the_name() {
        for c in NAME.chars() {
            assert!(letter(c).is_some(), "no letterform for {c:?}");
        }
        assert_eq!(name_row(0).chars().count(), name_width());
    }

    #[test]
    fn wordmark_reveals_left_to_right_and_then_stays() {
        assert_eq!(scene_at(ms(0), 7).name_columns, 0);
        assert_eq!(scene_at(NAME_REVEAL, 7).name_columns, name_width());
    }

    #[test]
    fn layout_leaves_room_for_name_spine_tagline_and_prompt() {
        assert_eq!(HEIGHT, 3 + 1 + 15 + 1 + 1 + 2);
        assert!(name_width() <= usize::from(WIDTH));
    }

    #[test]
    fn spine_has_a_node_for_every_crate() {
        assert_eq!(spine_rows(7), 15);
    }

    #[test]
    fn spine_grows_from_nothing_to_full() {
        assert_eq!(scene_at(ms(0), 7).spine_grown, 0);
        assert_eq!(scene_at(GROW, 7).spine_grown, spine_rows(7));
    }

    #[test]
    fn grains_hang_one_after_another_alternating_sides() {
        let early = scene_at(ms(1_500), 7);
        assert_eq!(early.grains.len(), 1, "the first grain starts on time");
        assert!(early.grains[0].right);
        let later = scene_at(ms(1_500 + 450 * 3), 7);
        assert_eq!(later.grains.len(), 4);
        assert!(!later.grains[1].right, "odd crates hang on the left");
        assert_eq!(later.grains[3].row, 7, "node rows are two apart");
    }

    #[test]
    fn every_grain_has_hung_before_the_prompt() {
        let scene = scene_at(PROMPT_DELAY, CRATES.len());
        assert_eq!(scene.grains.len(), CRATES.len());
        assert!(scene.grains.iter().all(|g| g.slide == 1.0));
    }

    #[test]
    fn tagline_types_in_then_stays_whole() {
        assert_eq!(scene_at(ms(0), 7).tagline_chars, 0);
        assert_eq!(scene_at(ms(4_600 + 1_000), 7).tagline_chars, TAGLINE.chars().count());
    }

    #[test]
    fn prompt_waits_for_the_intro_and_blinks() {
        assert!(!scene_at(ms(4_999), 7).prompt_lit);
        assert!(scene_at(ms(5_000), 7).prompt_lit);
        assert!(!scene_at(ms(5_800), 7).prompt_lit, "off on the second half of the blink");
    }

    #[test]
    fn draw_writes_the_name_the_crates_the_tagline_and_the_prompt() {
        let area = Rect::new(0, 0, 80, 26);
        let palette = Palette::new(super::super::palette::Mode::Dark, true);
        let screen_at = |elapsed: Duration| {
            let mut buffer = Buffer::empty(area);
            draw(&mut buffer, area, elapsed, &CRATES, palette);
            (0..area.height)
                .map(|y| (0..area.width).map(|x| buffer[(x, y)].symbol().to_string()).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
        };

        let settled = screen_at(ms(6_000));
        assert!(settled.contains(&name_row(1)), "the wordmark is drawn");
        assert!(settled.contains("rachis-providers"), "the last crate hangs on the spine");
        assert!(settled.contains(TAGLINE), "the tagline has finished typing");
        assert!(screen_at(PROMPT_DELAY).contains(PROMPT), "the prompt is lit at its first beat");
    }
}
