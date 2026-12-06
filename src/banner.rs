//! Procedural ASCII bat artwork for the `.Bat` startup banner.
//!
//! The artwork is generated, never stored: a seeded PRNG picks wing span,
//! rise, membrane thickness, scallop count/depth, finger struts and
//! contour linework, then the right wing is drawn parametrically and
//! mirrored, so every illustration is symmetric and recognisably a bat.
//! The same seed always produces the same illustration (development and
//! testing use `--seed` / `DOTBAT_BANNER_SEED` / `[appearance] banner_seed`).
//!
//! Rendering is restrained: one accent colour for edges and struts,
//! neutral dim tones inside the membrane. Truecolor, 256-colour, plain
//! ANSI and monochrome modes are supported; `NO_COLOR` always wins.

use std::collections::HashMap;

/// How artwork should be coloured. `Auto` resolves from the environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    Auto,
    TrueColor,
    Color256,
    Ansi,
    Mono,
}

impl ColorMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "auto" => Some(ColorMode::Auto),
            "truecolor" => Some(ColorMode::TrueColor),
            "256" => Some(ColorMode::Color256),
            "ansi" => Some(ColorMode::Ansi),
            "mono" => Some(ColorMode::Mono),
            _ => None,
        }
    }

    pub fn names() -> &'static str {
        "auto, truecolor, 256, ansi, mono"
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved {
    Mono,
    Ansi,
    Color256,
    TrueColor,
}

/// Resolve a requested mode against the environment. `NO_COLOR` (per
/// no-color.org) forces monochrome regardless of any other setting.
pub fn resolve_mode(requested: ColorMode, stdout_is_tty: bool) -> Resolved {
    if std::env::var_os("NO_COLOR").is_some() {
        return Resolved::Mono;
    }
    match requested {
        ColorMode::Mono => Resolved::Mono,
        ColorMode::TrueColor => Resolved::TrueColor,
        ColorMode::Color256 => Resolved::Color256,
        ColorMode::Ansi => Resolved::Ansi,
        ColorMode::Auto => {
            if std::env::var_os("DOTBAT_FORCE_COLOR").is_some()
                || std::env::var_os("ORRERY_FORCE_COLOR").is_some()
            {
                return Resolved::TrueColor;
            }
            if !stdout_is_tty {
                return Resolved::Mono;
            }
            match std::env::var("COLORTERM") {
                Ok(value) if value == "truecolor" || value == "24bit" => Resolved::TrueColor,
                _ => {
                    let term = std::env::var("TERM").unwrap_or_default();
                    if term.contains("256color") {
                        Resolved::Color256
                    } else if term.is_empty() || term == "dumb" {
                        Resolved::Mono
                    } else {
                        Resolved::Ansi
                    }
                }
            }
        }
    }
}

/// Small deterministic PRNG (splitmix64). No external dependency, and the
/// sequence only depends on the seed, so artwork is reproducible anywhere.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9e37_79b9_7f4a_7c15))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform integer in `0..bound` (bound must be > 0).
    pub fn below(&mut self, bound: u64) -> u64 {
        self.next_u64() % bound
    }

    /// Uniform integer in `min..=max`.
    pub fn range(&mut self, min: i32, max: i32) -> i32 {
        debug_assert!(max >= min);
        min + self.below((max - min + 1) as u64) as i32
    }
}

/// Default seed for a fresh session: wall-clock nanos mixed with the PID.
pub fn random_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    nanos ^ ((std::process::id() as u64) << 32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    Empty,
    /// Silhouette boundary and body outline.
    Edge,
    /// Decorative inner contour following the wing edges.
    Contour,
    /// Solid body interior.
    Body,
    /// Membrane interior; payload is depth from the nearest edge (0 = shallow).
    Interior(u32),
    /// Deep membrane interior (same glyph family, darker tone).
    Deep,
}

/// Parameters drawn from the seed. Geometry only; survives mirroring.
///
/// Silhouette follows the classic bat-emblem construction: the leading
/// edge sweeps down and out from the shoulders to pointed wingtips, and
/// the trailing edge returns in scalloped arcs (deep at finger tips,
/// lifting between them) to meet the body above a short tail point.
#[derive(Debug, Clone)]
struct Params {
    half_width: i32,
    shoulder: i32,
    tip_drop: i32,
    attach: i32,
    scallops: i32,
    scallop_amp: i32,
    contour_bottom: bool,
    tall: bool,
}

fn draw_params(rng: &mut Rng, half_width: i32) -> Params {
    let shoulder = rng.range(2, 3);
    Params {
        half_width,
        shoulder,
        tip_drop: rng.range(3, 6),
        attach: shoulder + rng.range(4, 6),
        scallops: rng.range(2, 3),
        scallop_amp: rng.range(2, 3),
        contour_bottom: rng.below(2) == 0,
        tall: rng.below(3) == 0,
    }
}

/// Leading (upper) edge row at distance `x` from the centre: stays near
/// shoulder height through the inner wing, then curves down to the tip.
fn wing_top(params: &Params, x: i32) -> i32 {
    let frac = x as f64 / params.half_width.max(1) as f64;
    params.shoulder + (params.tip_drop as f64 * frac.powf(1.3)).round() as i32
}

/// Trailing (lower) edge row at `x`: interpolates from the body attach
/// point to the wingtip, lifted between finger tips by the scallops.
fn wing_bottom(params: &Params, x: i32) -> i32 {
    let frac = x as f64 / params.half_width.max(1) as f64;
    let tip_y = params.shoulder + params.tip_drop;
    let base = params.attach as f64 + (tip_y - params.attach) as f64 * frac;
    let envelope = (std::f64::consts::PI * frac).sin().powf(0.7);
    let phase = 2.0 * std::f64::consts::PI * params.scallops as f64 * frac;
    let lift = params.scallop_amp as f64 * (0.5 - 0.5 * phase.cos()) * envelope;
    let bottom = (base - lift).round() as i32;
    bottom.max(wing_top(params, x))
}

fn set_cell(cells: &mut HashMap<(i32, i32), Cell>, x: i32, y: i32, cell: Cell) {
    let existing = cells.get(&(x, y)).copied();
    let rank = |c: Cell| match c {
        Cell::Empty => 0,
        Cell::Interior(_) | Cell::Deep => 1,
        Cell::Contour => 2,
        Cell::Body => 3,
        Cell::Edge => 4,
    };
    if rank(cell) >= existing.map(rank).unwrap_or(0) {
        cells.insert((x, y), cell);
    }
}

/// Build the cell grid for a seed. Coordinates are centred: x = 0 is the
/// body axis, y = 0 is the top row. The grid is symmetric by construction.
fn build_grid(seed: u64, half_width: i32) -> (HashMap<(i32, i32), Cell>, i32, i32) {
    let mut rng = Rng::new(seed);
    let params = draw_params(&mut rng, half_width);
    let mut cells: HashMap<(i32, i32), Cell> = HashMap::new();

    // --- Wings (right half; the left is its mirror image) ---
    for x in 0..=params.half_width {
        let top = wing_top(&params, x);
        let bottom = wing_bottom(&params, x);
        for y in top..=bottom {
            let depth = (y - top).min(bottom - y) as u32;
            let cell = if y == top || y == bottom {
                Cell::Edge
            } else if depth == 1 && (y == top + 1 || params.contour_bottom) {
                Cell::Contour
            } else if depth >= 3 {
                Cell::Deep
            } else {
                Cell::Interior(depth)
            };
            set_cell(&mut cells, x, y, cell);
            set_cell(&mut cells, -x, y, cell);
        }
    }

    // --- Body: ears, head, tapering torso and tail point ---
    let shoulder = params.shoulder;
    // Ear points (geometric, no facial features).
    for sx in [-1, 1] {
        set_cell(&mut cells, sx, shoulder - 2, Cell::Edge);
        set_cell(&mut cells, sx, shoulder - 1, Cell::Edge);
    }
    let body_bottom_extra: i32 = if params.tall { 1 } else { 0 };
    for y in (shoulder - 1)..=(shoulder + 4 + body_bottom_extra) {
        let half: i32 = if y <= shoulder + 3 { 1 } else { 0 };
        for x in -half..=half {
            let edge = x.abs() == half || y == shoulder - 1;
            set_cell(&mut cells, x, y, if edge { Cell::Edge } else { Cell::Body });
        }
    }
    // Short tail point below the torso.
    let tail_tip = shoulder + 5 + body_bottom_extra;
    set_cell(&mut cells, 0, tail_tip, Cell::Edge);

    let min_y = cells.keys().map(|(_, y)| *y).min().unwrap_or(0);
    let max_y = cells.keys().map(|(_, y)| *y).max().unwrap_or(0);
    (cells, min_y, max_y)
}

fn cell_char(cell: Cell) -> char {
    match cell {
        Cell::Empty => ' ',
        Cell::Edge => '█',
        Cell::Contour => '▓',
        Cell::Body => '█',
        Cell::Deep => '░',
        Cell::Interior(_) => '▒',
    }
}

/// Accent RGB per theme (matches the Starship palettes in dotfiles/).
fn theme_accent(theme: &str) -> (u8, u8, u8) {
    match theme {
        "bat-ultraviolet" => (167, 139, 250),
        "bat-ice" => (125, 211, 252),
        _ => (139, 124, 246), // bat-midnight (default)
    }
}

fn rgb_to_256(r: u8, g: u8, b: u8) -> u8 {
    let cube = |v: u8| -> u8 {
        let scaled = v as u16 * 6 / 256;
        scaled.min(5) as u8
    };
    16 + 36 * cube(r) + 6 * cube(g) + cube(b)
}

#[derive(Clone, Copy)]
struct Palette {
    edge: (u8, u8, u8),
    contour: (u8, u8, u8),
    interior: (u8, u8, u8),
    deep: (u8, u8, u8),
}

fn palette_for(theme: &str) -> Palette {
    let accent = theme_accent(theme);
    let dim = |factor: f64| -> (u8, u8, u8) {
        (
            (accent.0 as f64 * factor) as u8,
            (accent.1 as f64 * factor) as u8,
            (accent.2 as f64 * factor) as u8,
        )
    };
    Palette {
        edge: accent,
        contour: dim(0.72),
        interior: (148, 143, 168),
        deep: dim(0.45),
    }
}

fn paint_cell(out: &mut String, cell: Cell, resolved: Resolved, palette: &Palette) {
    let ch = cell_char(cell);
    match resolved {
        Resolved::Mono => {
            out.push(ch);
        }
        Resolved::Ansi => {
            // Basic ANSI: accent violet for edges/struts/body, dim elsewhere.
            let code = match cell {
                Cell::Edge | Cell::Body => "\u{1b}[1;35m",
                Cell::Contour => "\u{1b}[2;35m",
                Cell::Deep | Cell::Interior(_) => "\u{1b}[2m",
                Cell::Empty => "",
            };
            if code.is_empty() {
                out.push(ch);
            } else {
                out.push_str(code);
                out.push(ch);
                out.push_str("\u{1b}[0m");
            }
        }
        Resolved::Color256 => {
            let (r, g, b) = match cell {
                Cell::Edge | Cell::Body => palette.edge,
                Cell::Contour => palette.contour,
                Cell::Deep => palette.deep,
                Cell::Interior(_) => palette.interior,
                Cell::Empty => {
                    out.push(ch);
                    return;
                }
            };
            out.push_str(&format!(
                "\u{1b}[38;5;{}m{}\u{1b}[0m",
                rgb_to_256(r, g, b),
                ch
            ));
        }
        Resolved::TrueColor => {
            let (r, g, b) = match cell {
                Cell::Edge | Cell::Body => palette.edge,
                Cell::Contour => palette.contour,
                Cell::Deep => palette.deep,
                Cell::Interior(_) => palette.interior,
                Cell::Empty => {
                    out.push(ch);
                    return;
                }
            };
            out.push_str(&format!("\u{1b}[38;2;{};{};{}m{}\u{1b}[0m", r, g, b, ch));
        }
    }
}

/// Render the artwork rows for `seed`. `half_width` is the wing length
/// from the body axis (total width is `2 * half_width + 1` cells).
/// Rows are left-padded to full width and right-trimmed.
pub fn render_art(seed: u64, mode: ColorMode, theme: &str, half_width: i32) -> Vec<String> {
    let resolved = resolve_mode(mode, std::io::IsTerminal::is_terminal(&std::io::stdout()));
    render_art_resolved(seed, resolved, theme, half_width)
}

pub fn render_art_resolved(
    seed: u64,
    resolved: Resolved,
    theme: &str,
    half_width: i32,
) -> Vec<String> {
    let half_width = half_width.clamp(8, 30);
    let (cells, min_y, max_y) = build_grid(seed, half_width);
    let palette = palette_for(theme);
    let mut rows = Vec::new();
    for y in min_y..=max_y {
        let mut row = String::new();
        for x in -half_width..=half_width {
            let cell = cells.get(&(x, y)).copied().unwrap_or(Cell::Empty);
            paint_cell(&mut row, cell, resolved, &palette);
        }
        rows.push(row.trim_end().to_string());
    }
    rows
}

/// Monochrome rows (no colour decisions involved), full-width and
/// untrimmed on the right so symmetry can be verified exactly.
pub fn generate_mono(seed: u64, half_width: i32) -> Vec<String> {
    let half_width = half_width.clamp(8, 30);
    let (cells, min_y, max_y) = build_grid(seed, half_width);
    let mut rows = Vec::new();
    for y in min_y..=max_y {
        let mut row = String::new();
        for x in -half_width..=half_width {
            row.push(cell_char(
                cells.get(&(x, y)).copied().unwrap_or(Cell::Empty),
            ));
        }
        rows.push(row);
    }
    rows
}

/// Layout: artwork beside the system panel on wide terminals, stacked
/// above it on narrow ones. Artwork half-width scales with the terminal
/// so narrow layouts stay compact instead of overflowing.
pub fn render(
    sections: &[crate::system::Section],
    theme: &str,
    seed: u64,
    mode: ColorMode,
    width: usize,
    style: &crate::ui::Style,
) -> String {
    let half_width = ((width / 4) as i32).clamp(8, 24);
    let art = render_art(seed, mode, theme, half_width);
    if sections.is_empty() {
        return art.join("\n");
    }
    let info = crate::system::render_lines(sections, style);
    let art_width = art
        .iter()
        .map(|line| crate::ui::visible_len(line))
        .max()
        .unwrap_or(0);
    let info_width = info
        .iter()
        .map(|line| crate::ui::visible_len(line))
        .max()
        .unwrap_or(0);
    if width >= art_width + info_width + 4 {
        let rows = art.len().max(info.len());
        let mut lines = Vec::new();
        for i in 0..rows {
            let left = art.get(i).cloned().unwrap_or_default();
            let right = info.get(i).cloned().unwrap_or_default();
            if right.is_empty() {
                lines.push(left);
            } else {
                let pad = art_width.saturating_sub(crate::ui::visible_len(&left));
                lines.push(format!("{left}{}  {right}", " ".repeat(pad)));
            }
        }
        lines.join("\n")
    } else {
        let mut lines = art;
        lines.push(String::new());
        lines.extend(info);
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic_per_seed() {
        assert_eq!(generate_mono(42, 20), generate_mono(42, 20));
        assert_eq!(generate_mono(7, 16), generate_mono(7, 16));
    }

    #[test]
    fn different_seeds_vary_the_artwork() {
        let a = generate_mono(42, 20);
        let b = generate_mono(1337, 20);
        let c = generate_mono(2024, 20);
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(b, c);
    }

    #[test]
    fn artwork_is_symmetric_and_recognisable() {
        for seed in [1u64, 42, 1337, 99_991] {
            let rows = generate_mono(seed, 20);
            assert!(!rows.is_empty());
            for row in &rows {
                let reversed: String = row.chars().rev().collect();
                assert_eq!(*row, reversed, "row not symmetric (seed {seed}): {row:?}");
            }
            // A bat has filled cells on most rows and spans nearly full width.
            let filled = rows.iter().filter(|r| r.trim() != "").count();
            assert!(filled >= 8, "seed {seed}: only {filled} filled rows");
            let widest = rows
                .iter()
                .map(|r| r.trim_end().chars().count())
                .max()
                .unwrap();
            assert!(widest >= 36, "seed {seed}: widest row {widest}");
            // No cartoon face: ears/body are geometric; just ensure content.
            assert!(rows.iter().any(|r| r.contains('█')));
        }
    }

    #[test]
    fn mono_mode_has_no_escape_codes() {
        // NO_COLOR handling is environment-based; the resolved renderer
        // itself must stay plain in Mono mode.
        for row in render_art_resolved(42, Resolved::Mono, "bat-midnight", 20) {
            assert!(!row.contains('\u{1b}'), "mono row has escapes: {row:?}");
        }
    }

    #[test]
    fn colour_modes_emit_expected_sequences() {
        let truecolor = render_art_resolved(42, Resolved::TrueColor, "bat-midnight", 20).join("\n");
        assert!(truecolor.contains("\u{1b}[38;2;"), "no truecolor codes");
        let c256 = render_art_resolved(42, Resolved::Color256, "bat-ice", 20).join("\n");
        assert!(c256.contains("\u{1b}[38;5;"), "no 256-colour codes");
        let ansi = render_art_resolved(42, Resolved::Ansi, "bat-midnight", 20).join("\n");
        assert!(ansi.contains("\u{1b}["), "no ansi codes");
        assert!(ansi.contains("\u{1b}[1;35m"), "ansi accent missing");
    }

    #[test]
    fn rng_range_and_below_stay_in_bounds() {
        let mut rng = Rng::new(7);
        for _ in 0..200 {
            assert!((2..=4).contains(&rng.range(2, 4)));
            assert!(rng.below(6) < 6);
        }
    }

    #[test]
    fn colour_names_round_trip() {
        for name in ["auto", "truecolor", "256", "ansi", "mono"] {
            assert!(ColorMode::parse(name).is_some());
        }
        assert!(ColorMode::parse("rainbow").is_none());
    }

    fn sample_sections() -> Vec<crate::system::Section> {
        vec![crate::system::Section {
            title: ".BAT".to_string(),
            rows: vec![
                ("Profile".to_string(), "standard".to_string()),
                ("Theme".to_string(), "bat-midnight".to_string()),
            ],
        }]
    }

    #[test]
    fn layout_is_side_by_side_on_wide_terminals() {
        let style = crate::ui::Style::new(false);
        let out = render(
            &sample_sections(),
            "bat-midnight",
            42,
            ColorMode::Mono,
            160,
            &style,
        );
        let same_line = out
            .lines()
            .any(|line| line.contains('█') && line.contains("Profile"));
        assert!(same_line, "expected art and panel on one line:\n{out}");
    }

    #[test]
    fn layout_stacks_on_narrow_terminals() {
        let style = crate::ui::Style::new(false);
        let out = render(
            &sample_sections(),
            "bat-midnight",
            42,
            ColorMode::Mono,
            40,
            &style,
        );
        let lines: Vec<&str> = out.lines().collect();
        let profile_at = lines
            .iter()
            .position(|l| l.contains("Profile"))
            .expect("profile row");
        let art_rows = lines.iter().take_while(|l| !l.is_empty()).count();
        assert!(
            profile_at > art_rows,
            "panel should follow the artwork:\n{out}"
        );
        // No stacked line mixes art and panel text.
        for line in &lines {
            assert!(
                !(line.contains('█') && line.contains("Profile")),
                "mixed layout on narrow terminal: {line:?}"
            );
        }
    }

    #[test]
    fn layout_art_only_ignores_sections() {
        let style = crate::ui::Style::new(false);
        let out = render(&[], "bat-midnight", 42, ColorMode::Mono, 160, &style);
        assert!(out.contains('█'));
        assert!(!out.contains("Profile"));
    }
}
