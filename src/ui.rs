//! Terminal output: truecolor palette, tables and small formatting helpers.

use std::io::{self, IsTerminal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Graphite,
    Violet,
    Lavender,
    Silver,
    Muted,
    Ultraviolet,
    Green,
    Yellow,
    Red,
    White,
}

impl Color {
    fn rgb(self) -> &'static str {
        match self {
            Color::Graphite => "18;16;26",
            Color::Violet => "139;124;246",
            Color::Lavender => "196;181;253",
            Color::Silver => "201;199;212",
            Color::Muted => "107;104;128",
            Color::Ultraviolet => "167;139;250",
            Color::Green => "134;239;172",
            Color::Yellow => "253;224;171",
            Color::Red => "252;165;165",
            Color::White => "238;236;248",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub enabled: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self::detect()
    }
}

impl Style {
    pub fn detect() -> Self {
        let enabled = if std::env::var_os("NO_COLOR").is_some() {
            false
        } else if std::env::var_os("ORRERY_FORCE_COLOR").is_some() {
            true
        } else {
            io::stdout().is_terminal()
        };
        Self { enabled }
    }

    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub fn paint(&self, text: &str, color: Color, bold: bool, dim: bool) -> String {
        if !self.enabled {
            return text.to_string();
        }
        let mut codes = vec![format!("38;2;{}", color.rgb())];
        if bold {
            codes.push("1".to_string());
        }
        if dim {
            codes.push("2".to_string());
        }
        format!("\u{1b}[{}m{}\u{1b}[0m", codes.join(";"), text)
    }

    pub fn ok(&self, text: &str) -> String {
        self.paint(text, Color::Green, true, false)
    }

    pub fn warn(&self, text: &str) -> String {
        self.paint(text, Color::Yellow, true, false)
    }

    pub fn fail(&self, text: &str) -> String {
        self.paint(text, Color::Red, true, false)
    }

    pub fn muted(&self, text: &str) -> String {
        self.paint(text, Color::Muted, false, false)
    }

    pub fn accent(&self, text: &str) -> String {
        self.paint(text, Color::Violet, true, false)
    }

    pub fn heading(&self, text: &str) -> String {
        self.paint(text, Color::Lavender, true, false)
    }

    pub fn bold(&self, text: &str) -> String {
        self.paint(text, Color::White, true, false)
    }
}

pub fn say(message: &str) {
    println!("{message}");
}

pub fn step(style: &Style, message: &str) {
    println!(
        "{} {}",
        style.paint("◆", Color::Violet, true, false),
        style.bold(message)
    );
}

pub fn ok(style: &Style, message: &str) {
    println!("{} {}", style.ok("✓"), message);
}

pub fn warn(style: &Style, message: &str) {
    println!("{} {}", style.warn("!"), message);
}

pub fn fail(style: &Style, message: &str) {
    println!("{} {}", style.fail("×"), message);
}

pub fn info(style: &Style, message: &str) {
    println!("{} {}", style.muted("·"), message);
}

pub fn rule(style: &Style, width: usize) {
    println!("{}", style.muted(&"─".repeat(width)));
}

pub fn display_path(path: &std::path::Path, home: &std::path::Path) -> String {
    if path == home {
        return "~".to_string();
    }
    if let Ok(rest) = path.strip_prefix(home) {
        return format!("~/{}", rest.display());
    }
    path.display().to_string()
}

pub fn visible_len(text: &str) -> usize {
    let mut count = 0;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next == 'm' || next == 'K' {
                    break;
                }
            }
        } else {
            count += 1;
        }
    }
    count
}

pub fn print_table(headers: &[&str], rows: &[Vec<String>]) {
    let style = Style::detect();
    let mut widths: Vec<usize> = headers.iter().map(|header| header.len()).collect();
    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            if index < widths.len() {
                widths[index] = widths[index].max(visible_len(cell));
            }
        }
    }
    let header_line = headers
        .iter()
        .enumerate()
        .map(|(index, header)| pad(header, widths[index]))
        .collect::<Vec<_>>()
        .join("  ");
    println!("  {}", style.heading(&header_line));
    println!(
        "  {}",
        style.muted(
            &widths
                .iter()
                .map(|width| "─".repeat(*width))
                .collect::<Vec<_>>()
                .join("  ")
        )
    );
    for row in rows {
        let line = row
            .iter()
            .enumerate()
            .map(|(index, cell)| {
                pad(
                    cell,
                    widths.get(index).copied().unwrap_or(visible_len(cell)),
                )
            })
            .collect::<Vec<_>>()
            .join("  ");
        println!("  {line}");
    }
}

fn pad(text: &str, width: usize) -> String {
    let visible = visible_len(text);
    format!("{text}{}", " ".repeat(width.saturating_sub(visible)))
}

pub fn prompt_yes(style: &Style, question: &str, default: bool) -> bool {
    use std::io::{BufRead, Write};
    let suffix = if default { " [Y/n] " } else { " [y/N] " };
    if let Ok(mut tty) = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
    {
        let _ = write!(tty, "{}{}", style.heading(question), suffix);
        let _ = tty.flush();
        let mut answer = String::new();
        let mut reader = io::BufReader::new(tty);
        if reader.read_line(&mut answer).is_err() {
            return false;
        }
        let answer = answer.trim().to_lowercase();
        if answer.is_empty() {
            return default;
        }
        return answer == "y" || answer == "yes";
    }
    if !io::stdin().is_terminal() {
        return false;
    }
    print!("{}{}", style.heading(question), suffix);
    let _ = io::stdout().flush();
    let mut answer = String::new();
    if io::stdin().read_line(&mut answer).is_err() {
        return false;
    }
    let answer = answer.trim().to_lowercase();
    if answer.is_empty() {
        default
    } else {
        answer == "y" || answer == "yes"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_color_is_plain() {
        let style = Style::new(false);
        assert_eq!(style.ok("hello"), "hello");
        assert_eq!(style.accent("hi"), "hi");
    }

    #[test]
    fn visible_length_ignores_ansi() {
        let style = Style::new(true);
        let painted = style.accent("hello");
        assert_eq!(visible_len(&painted), 5);
        assert_eq!(visible_len("plain"), 5);
    }
}
