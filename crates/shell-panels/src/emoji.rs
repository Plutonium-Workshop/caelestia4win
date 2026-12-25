//! Emoji picker with real search over the bundled emoji table.

use crate::*;

pub fn draw_emoji(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    c.card(&skin, Rect::new(0.0, 0.0, w, h), skin.r(28.0), skin.panel());
    c.g.text("Emoji", Rect::new(24.0, 20.0, 200.0, 28.0), &skin.ts(18.0, 600, skin.on()));
    let close = Rect::new(w - 50.0, 18.0, 32.0, 32.0);
    c.icon_button(&skin, "emoji.close", close, "close", 18.0, false, Action::ClosePanel);
    let field = Rect::new(20.0, 58.0, w - 40.0, 46.0);
    let focused = ui.focus == Some(TextField::EmojiSearch);
    c.text_field(
        &skin,
        "emoji.search",
        field,
        &ui.emoji_search,
        "Search emoji…",
        focused,
        TextField::EmojiSearch,
        Some("search"),
        if ui.emoji_search.is_empty() { None } else { Some(("close", Action::EmojiClear)) },
    );
    let results = shell_core::emoji::search(&ui.emoji_search);
    let grid = Rect::new(20.0, 116.0, w - 40.0, h - 164.0);
    if results.is_empty() {
        c.g.icon("search_off", Rect::new(grid.cx() - 22.0, grid.y + 60.0, 44.0, 44.0), 40.0, skin.variant().with_alpha(0.6));
        c.g.text("No emoji found", Rect::new(grid.x, grid.y + 112.0, grid.w, 22.0), &skin.ts(13.0, 500, skin.variant()).align(HAlign::Center));
    }
    let cols = 8usize;
    let cell = (grid.w / cols as f32).min(48.0);
    let total_w = cell * cols as f32;
    let x0 = grid.x + (grid.w - total_w) * 0.5;
    let rows = ((grid.h / cell).floor() as usize).max(1);
    for (i, e) in results.iter().take(cols * rows).enumerate() {
        let col = i % cols;
        let row = i / cols;
        let r = Rect::new(x0 + col as f32 * cell + 2.0, grid.y + row as f32 * cell + 2.0, cell - 4.0, cell - 4.0);
        let id = format!("emoji.{i}");
        let hv = c.hover(&id);
        if hv > 0.01 {
            c.g.fill_round(r, 12.0, skin.palette.on_surface.with_alpha(0.12 * hv));
        }
        c.g.text(e.glyph, r, &skin.ts(24.0, 400, skin.on()).font(shell_renderer::FontFace::Emoji).align(HAlign::Center));
        c.hit(&id, r, Action::CopyText(e.glyph.to_string()));
    }
    // Footer: confirmation after a copy, otherwise a short usage hint.
    let footer = if ui.emoji_picked.is_some() {
        Some("Copied to clipboard".to_string())
    } else if !results.is_empty() {
        let first = results[0];
        Some(format!("Click an emoji to copy it — try searching \"{}\"", first.keywords.split(',').next().unwrap_or("smile").trim()))
    } else {
        None
    };
    if let Some(line) = footer {
        c.g.text(&line, Rect::new(20.0, h - 36.0, w - 40.0, 18.0), &skin.ts(10.5, 400, skin.variant()).align(HAlign::Center));
    }
}
