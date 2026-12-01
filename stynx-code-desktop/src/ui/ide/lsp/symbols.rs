use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, WindowExt as _, v_flex};
use gpui_kit::{
    App, Entity, InteractiveElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, px,
};
use lsp_types::{DocumentSymbolResponse, SymbolKind};

use crate::state::ide::IdeState;

#[derive(Clone)]
pub(super) struct SymbolEntry {
    name: String,
    detail: String,
    depth: usize,
    line: u32,
    column: u32,
}

pub(super) fn flatten_symbols(response: Option<DocumentSymbolResponse>) -> Vec<SymbolEntry> {
    fn walk(symbols: &[lsp_types::DocumentSymbol], depth: usize, out: &mut Vec<SymbolEntry>) {
        for symbol in symbols {
            out.push(SymbolEntry {
                name: symbol.name.clone(),
                detail: format_kind(symbol.kind).to_string(),
                depth,
                line: symbol.selection_range.start.line + 1,
                column: symbol.selection_range.start.character + 1,
            });
            if let Some(children) = &symbol.children {
                walk(children, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    match response {
        Some(DocumentSymbolResponse::Nested(symbols)) => walk(&symbols, 0, &mut out),
        Some(DocumentSymbolResponse::Flat(symbols)) => out.extend(symbols.into_iter().map(|symbol| SymbolEntry {
            detail: format_kind(symbol.kind).to_string(),
            name: symbol.name,
            depth: 0,
            line: symbol.location.range.start.line + 1,
            column: symbol.location.range.start.character + 1,
        })),
        None => {}
    }
    out
}

fn format_kind(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::FUNCTION | SymbolKind::METHOD => "function",
        SymbolKind::CLASS | SymbolKind::STRUCT => "type",
        SymbolKind::ENUM => "enum",
        SymbolKind::INTERFACE => "interface",
        SymbolKind::MODULE | SymbolKind::NAMESPACE => "module",
        SymbolKind::CONSTANT => "constant",
        SymbolKind::VARIABLE => "variable",
        SymbolKind::FIELD | SymbolKind::PROPERTY => "field",
        _ => "symbol",
    }
}

pub(super) fn show_symbols(ide: Entity<IdeState>, path: String, symbols: Vec<SymbolEntry>, window: &mut Window, cx: &mut App) {
    if symbols.is_empty() {
        ide.update(cx, |ide, cx| ide.set_message("No symbols (is a language server running?)", cx));
        return;
    }
    window.open_dialog(cx, move |dialog, _, cx| {
        let palette = *crate::ui::theme::get_palette(cx);
        let rows = symbols.iter().enumerate().map(|(index, symbol)| {
            let ide = ide.clone();
            let path = path.clone();
            let (line, column) = (symbol.line, symbol.column);
            Button::new(SharedString::from(format!("symbol-{index}")))
                .ghost()
                .small()
                .w_full()
                .pl(px(8. + symbol.depth as f32 * 14.))
                .label(format!("{}  ·  {}  ·  L{}", symbol.name, symbol.detail, symbol.line))
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    let path = path.clone();
                    ide.update(cx, |ide, cx| ide.open_file_at(path, Some((line, column)), window, cx));
                })
        });
        dialog
            .w(px(520.))
            .title("Go to Symbol")
            .child(
                v_flex()
                    .id("symbols")
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .text_color(palette.label)
                    .children(rows),
            )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nested_symbols_flatten_with_depth() {
        let json = serde_json::json!([{
            "name": "Outer", "kind": 23,
            "range": {"start": {"line": 0, "character": 0}, "end": {"line": 9, "character": 1}},
            "selectionRange": {"start": {"line": 0, "character": 7}, "end": {"line": 0, "character": 12}},
            "children": [{
                "name": "inner", "kind": 12,
                "range": {"start": {"line": 2, "character": 4}, "end": {"line": 4, "character": 5}},
                "selectionRange": {"start": {"line": 2, "character": 7}, "end": {"line": 2, "character": 12}}
            }]
        }]);
        let symbols = flatten_symbols(serde_json::from_value(json).ok());
        assert_eq!(symbols.len(), 2);
        assert_eq!((symbols[1].depth, symbols[1].line, symbols[1].detail.as_str()), (1, 3, "function"));
        assert_eq!(symbols[0].detail, "type");
    }
}
