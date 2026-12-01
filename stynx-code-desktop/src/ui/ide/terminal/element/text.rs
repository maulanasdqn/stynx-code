use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, Font, FontFeatures, Hsla, Pixels, ShapedLine, Size, StrikethroughStyle, TextRun, UnderlineStyle, Window,
    font, px, size,
};

use super::super::colors::{TerminalColors, to_hsla};

const LINE_HEIGHT: f32 = 1.35;

pub(super) struct Typeface {
    font: Font,
    font_size: Pixels,
    pub(super) cell: Size<Pixels>,
}

impl Typeface {
    pub(super) fn new(window: &Window, cx: &App) -> Self {
        let theme = cx.theme();
        let font = Font { features: FontFeatures::disable_ligatures(), ..font(theme.mono_font_family.clone()) };
        let font_size = theme.mono_font_size;
        let text_system = window.text_system();
        let width = text_system
            .advance(text_system.resolve_font(&font), font_size, 'm')
            .map_or(font_size * 0.6, |advance| advance.width);
        Self { font, font_size, cell: size(width, (font_size * LINE_HEIGHT).round()) }
    }

    pub(super) fn shape(&self, text: String, style: &TextStyle, window: &Window) -> ShapedLine {
        let run = style.run(text.len(), &self.font);
        window.text_system().shape_line(text.into(), self.font_size, &[run], Some(self.cell.width))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct TextStyle {
    color: Hsla,
    bold: bool,
    italic: bool,
    underline: Option<UnderlineStyle>,
    strikethrough: bool,
}

impl TextStyle {
    fn decorated(&self) -> bool {
        self.underline.is_some() || self.strikethrough
    }

    fn run(&self, len: usize, font: &Font) -> TextRun {
        let mut font = font.clone();
        if self.bold {
            font = font.bold();
        }
        if self.italic {
            font = font.italic();
        }
        TextRun {
            len,
            font,
            color: self.color,
            background_color: None,
            underline: self.underline,
            strikethrough: self
                .strikethrough
                .then_some(StrikethroughStyle { thickness: px(1.), color: Some(self.color) }),
        }
    }
}

pub(super) struct TextBatch {
    pub(super) line: usize,
    pub(super) column: usize,
    pub(super) columns: usize,
    pub(super) text: String,
    pub(super) style: TextStyle,
    sealed: bool,
}

#[derive(Default)]
pub(super) struct TextBatches(pub(super) Vec<TextBatch>);

impl TextBatches {
    pub(super) fn push(&mut self, line: usize, column: usize, cell: &Cell, style: TextStyle) {
        let wide = cell.flags.contains(Flags::WIDE_CHAR);
        let blank = matches!(cell.c, ' ' | '\t') && cell.zerowidth().is_none() && !style.decorated();
        let joins = self.0.last().is_some_and(|last| {
            !last.sealed
                && !wide
                && last.line == line
                && last.column + last.columns == column
                && (last.style == style || (blank && !last.style.decorated()))
        });
        if !joins && blank {
            return;
        }
        if !joins {
            self.0.push(TextBatch { line, column, columns: 0, text: String::new(), style, sealed: false });
        }
        let batch = self.0.last_mut().expect("a batch was just ensured");
        batch.text.push(if cell.c == '\t' { ' ' } else { cell.c });
        batch.text.extend(cell.zerowidth().into_iter().flatten());
        batch.columns += if wide { 2 } else { 1 };
        batch.sealed = wide;
    }
}

pub(super) fn build_text_style(cell: &Cell, foreground: Hsla, colors: &TerminalColors, overrides: &Colors) -> TextStyle {
    let flags = cell.flags;
    let underline = flags.intersects(Flags::ALL_UNDERLINES).then(|| UnderlineStyle {
        thickness: px(1.),
        color: Some(cell.underline_color().map_or(foreground, |color| to_hsla(colors.resolve(color, overrides)))),
        wavy: flags.contains(Flags::UNDERCURL),
    });
    TextStyle {
        color: foreground,
        bold: flags.contains(Flags::BOLD),
        italic: flags.contains(Flags::ITALIC),
        underline,
        strikethrough: flags.contains(Flags::STRIKEOUT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_cell(c: char, flags: Flags) -> Cell {
        Cell { c, flags, ..Cell::default() }
    }

    fn build_style(color: u32) -> TextStyle {
        TextStyle {
            color: gpui_kit::rgb(color).into(),
            bold: false,
            italic: false,
            underline: None,
            strikethrough: false,
        }
    }

    #[test]
    fn test_batches_join_runs_and_skip_padding() {
        let mut batches = TextBatches::default();
        for (column, c) in "ls  -la".chars().enumerate() {
            batches.push(0, column, &build_cell(c, Flags::empty()), build_style(0xffffff));
        }
        batches.push(0, 7, &build_cell(' ', Flags::empty()), build_style(0xffffff));
        batches.push(0, 10, &build_cell('x', Flags::empty()), build_style(0xffffff));
        batches.push(1, 0, &build_cell(' ', Flags::empty()), build_style(0xffffff));
        batches.push(1, 1, &build_cell('a', Flags::empty()), build_style(0xff0000));
        batches.push(1, 2, &build_cell('b', Flags::empty()), build_style(0x00ff00));
        let texts: Vec<_> = batches.0.iter().map(|batch| (batch.line, batch.column, batch.text.as_str())).collect();
        assert_eq!(texts, [(0, 0, "ls  -la "), (0, 10, "x"), (1, 1, "a"), (1, 2, "b")]);
    }

    #[test]
    fn test_wide_characters_end_their_batch() {
        let mut batches = TextBatches::default();
        batches.push(0, 0, &build_cell('a', Flags::empty()), build_style(0xffffff));
        batches.push(0, 1, &build_cell('日', Flags::WIDE_CHAR), build_style(0xffffff));
        batches.push(0, 3, &build_cell('b', Flags::empty()), build_style(0xffffff));
        let texts: Vec<_> = batches.0.iter().map(|batch| (batch.column, batch.columns, batch.text.as_str())).collect();
        assert_eq!(texts, [(0, 1, "a"), (1, 2, "日"), (3, 1, "b")]);
    }
}
