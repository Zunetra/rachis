//! The rachis tour: a short opening, then a browser for the seven crates.
//!
//! ```text
//! cargo run -p rachis --example tour
//! ```
//!
//! Options: `--list` prints the crates and exits, `--no-intro` skips the
//! opening, `--help` prints this. Environment: `RACHIS_THEME=light` picks the
//! light palette, `RACHIS_NO_INTRO` or `NO_COLOR` skip the opening. Without a
//! terminal on stdout the tour prints the list instead.

mod browser;
mod crates;
mod intro;
mod keys;
mod paging;
mod palette;

use std::env;
use std::io::{self, IsTerminal};
use std::time::Instant;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEventKind};

use browser::{Browser, Flow};
use crates::CRATES;
use palette::Palette;

/// Where the tour is.
#[derive(Debug, Clone, Copy)]
enum Phase {
    /// The opening scene, started at this instant.
    Intro(Instant),
    /// The spine sliding into the list, started at this instant.
    Morph(Instant),
    /// The browser, ready for keys.
    Browser,
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_usage();
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--list") || !io::stdout().is_terminal() {
        print_list();
        return Ok(());
    }

    let palette = Palette::new(
        palette::mode_from_env(env::var("RACHIS_THEME").ok().as_deref()),
        palette::truecolour_from_env(env::var("COLORTERM").ok().as_deref()),
    );
    let skip_intro = args.iter().any(|arg| arg == "--no-intro")
        || env::var_os("RACHIS_NO_INTRO").is_some()
        || env::var_os("NO_COLOR").is_some();

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, palette, skip_intro);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal, palette: Palette, skip_intro: bool) -> io::Result<()> {
    let size = terminal.size()?;
    let fits = size.width >= intro::WIDTH && size.height >= intro::HEIGHT;
    let mut phase = if skip_intro || !fits { Phase::Browser } else { Phase::Intro(Instant::now()) };
    let mut browser = Browser::new(palette);
    let names: Vec<&str> = CRATES.iter().map(|info| info.name).collect();

    loop {
        let now = Instant::now();
        if let Phase::Morph(started) = phase
            && now.saturating_duration_since(started) >= intro::MORPH
        {
            phase = Phase::Browser;
        }

        terminal.draw(|frame| {
            let area = frame.area();
            match phase {
                Phase::Intro(started) => {
                    intro::draw(frame.buffer_mut(), area, now.saturating_duration_since(started), &names, palette)
                }
                Phase::Morph(started) => {
                    browser.render(frame);
                    let share = intro::morph_share(now.saturating_duration_since(started));
                    intro::draw_morph(frame.buffer_mut(), area, share, Browser::spine_column(area), palette);
                }
                Phase::Browser => browser.render(frame),
            }
        })?;

        if !event::poll(intro::FRAME)? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        let ctrl_c = key.code == event::KeyCode::Char('c') && key.modifiers.contains(event::KeyModifiers::CONTROL);
        phase = match phase {
            // Ctrl+C always leaves during the opening; any other key moves on, as the prompt says.
            Phase::Intro(_) if ctrl_c => return Ok(()),
            Phase::Intro(_) => Phase::Morph(Instant::now()),
            Phase::Morph(_) => Phase::Browser,
            Phase::Browser => {
                if browser.handle_key(key) == Flow::Quit {
                    return Ok(());
                }
                Phase::Browser
            }
        };
    }
}

fn print_usage() {
    println!("rachis tour: browse the seven crates");
    println!();
    println!("  cargo run -p rachis --example tour [-- --list | --no-intro | --help]");
    println!();
    println!("  --list       print the crates and exit");
    println!("  --no-intro   skip the opening");
    println!("  RACHIS_THEME=light   use the light palette");
    println!("  RACHIS_NO_INTRO=1 or NO_COLOR=1   skip the opening");
}

fn print_list() {
    for info in &CRATES {
        println!("{:<18} {:<18} {}", info.name, info.section, info.summary);
    }
}
