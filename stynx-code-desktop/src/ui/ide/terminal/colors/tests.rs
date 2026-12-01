use super::*;

fn cell(fg: Color, bg: Color, flags: Flags) -> Cell {
    Cell { fg, bg, flags, ..Cell::default() }
}

#[test]
fn test_indexed_palette_covers_cube_and_grayscale() {
    let overrides = Colors::default();
    assert_eq!(DARK.indexed(1, &overrides), hex(0xff453a));
    assert_eq!(DARK.indexed(16, &overrides), hex(0x000000));
    assert_eq!(DARK.indexed(196, &overrides), hex(0xff0000));
    assert_eq!(DARK.indexed(110, &overrides), hex(0x87afd7));
    assert_eq!(DARK.indexed(231, &overrides), hex(0xffffff));
    assert_eq!(DARK.indexed(232, &overrides), hex(0x080808));
    assert_eq!(DARK.indexed(255, &overrides), hex(0xeeeeee));
    assert_eq!(DARK.indexed(FOREGROUND, &overrides), hex(0xdddddd));
    assert_eq!(LIGHT.indexed(BACKGROUND, &overrides), hex(0xffffff));
}

#[test]
fn test_osc_overrides_win() {
    let mut overrides = Colors::default();
    overrides[NamedColor::Red] = Some(hex(0x123456));
    assert_eq!(DARK.resolve(Color::Named(NamedColor::Red), &overrides), hex(0x123456));
    assert_eq!(DARK.resolve(Color::Indexed(1), &overrides), hex(0x123456));
    assert_eq!(DARK.resolve(Color::Spec(hex(0xabcdef)), &overrides), hex(0xabcdef));
}

#[test]
fn test_default_background_is_transparent() {
    let colors = DARK.cell(&Cell::default(), &Colors::default());
    assert_eq!(colors.foreground, to_hsla(hex(0xdddddd)));
    assert_eq!(colors.background, None);
}

#[test]
fn test_inverse_swaps_foreground_and_background() {
    let colors = DARK.cell(
        &cell(Color::Named(NamedColor::Foreground), Color::Named(NamedColor::Background), Flags::INVERSE),
        &Colors::default(),
    );
    assert_eq!(colors.foreground, to_hsla(hex(0x1e1e1e)));
    assert_eq!(colors.background, Some(to_hsla(hex(0xdddddd))));
}

#[test]
fn test_bold_brightens_base_colors() {
    let overrides = Colors::default();
    let bold = DARK.cell(&cell(Color::Named(NamedColor::Black), Color::Indexed(2), Flags::BOLD), &overrides);
    assert_eq!(bold.foreground, to_hsla(hex(0x636366)));
    assert_eq!(bold.background, Some(to_hsla(hex(0x32d74b))));
    let indexed =
        DARK.cell(&cell(Color::Indexed(0), Color::Named(NamedColor::Background), Flags::BOLD), &overrides);
    assert_eq!(indexed.foreground, to_hsla(hex(0x636366)));
}

#[test]
fn test_dim_fades_the_foreground() {
    let dim =
        LIGHT.cell(&cell(Color::Indexed(1), Color::Named(NamedColor::Background), Flags::DIM), &Colors::default());
    assert_eq!(dim.foreground, to_hsla(hex(0xff3b30)).opacity(DIM_ALPHA));
    assert_eq!(LIGHT.indexed(DIM_BLACK, &Colors::default()), hex(0x8e8e8f));
}
