//! Turns controller state into a [`Frame`] (what to draw) plus a [`HitMap`] (what is
//! clickable where). Look-and-feel constants live here and in [`layout`].

pub mod layout;
mod sprites;

use crate::controller::life::Figure;
use crate::controller::{ButtonAction, Controller};
use crate::games::Shape;
use crate::render::TextEngine;
use crate::render::{
    Align, DrawItem, Frame, Placement, Rgba, SpriteItem, TextItem, TextMarks, font_px,
};
use layout::{LabelBox, metrics::*};
pub use sprites::SpriteResolver;

mod colors {
    use crate::render::Rgba;

    pub const BUTTON: Rgba = Rgba::new(0.333, 0.137, 0.137, 1.0);
    pub const BUTTON_HOVER: Rgba = Rgba::new(1.0, 1.0, 1.0, 0.65);
    pub const BUTTON_DISABLED: Rgba = Rgba::new(0.333, 0.137, 0.137, 0.35);
    /// `#502F3F`
    pub const DIALOGUE_OUTLINE: Rgba = Rgba::new(0.314, 0.184, 0.247, 1.0);
    pub const POPUP_OPTION_OUTLINE: Rgba = Rgba::new(0.733, 0.333, 0.6, 1.0);
    pub const POPUP_OPTION_OUTLINE_HOVER: Rgba = Rgba::new(1.0, 0.666, 0.8, 1.0);
    pub const LOG_PAPER: Rgba = Rgba::new(1.0, 0.94, 0.97, 0.97);
    pub const LOG_BORDER: Rgba = Rgba::new(1.0, 0.74, 0.88, 1.0);
    /// DDLC's choice button text: `#000`, `#fa9` when hovered.
    pub const CHOICE_TEXT: Rgba = Rgba::new(0.0, 0.0, 0.0, 1.0);
    pub const CHOICE_TEXT_HOVER: Rgba = Rgba::new(1.0, 0.666, 0.6, 1.0);
}

/// Something clickable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Button {
        action: ButtonAction,
        enabled: bool,
    },
    /// Option `n` (0-based) of the open choice menu.
    Choice(usize),
    PopupOption(usize),
    /// A place on the board of a game.
    Spot(usize),
    /// An arrow of a button row that scrolls: one button to the left (-1) or right (1).
    ScrollButtons(isize),
}

/// Clickable regions of the last built frame.
#[derive(Debug, Default, Clone)]
pub struct HitMap {
    regions: Vec<(layout::Rect, Hit)>,
}

impl HitMap {
    pub fn hit(&self, point: (f32, f32)) -> Option<Hit> {
        self.regions
            .iter()
            .find(|(rect, _)| rect.contains(point))
            .map(|(_, hit)| *hit)
    }
}

/// Everything the frame builder needs besides the controller.
pub struct FrameContext<'a> {
    pub text: &'a mut TextEngine,
    pub sprites: &'a mut SpriteResolver,
    /// Cursor position in normalised window coordinates, if over the window.
    pub cursor: Option<(f32, f32)>,
    /// The first textbox button shown when there are too many for the window. Corrected here
    /// if it is too high.
    pub first_button: &'a mut usize,
}

/// Measures labels and converts the result to normalised units.
fn measure(
    text: &mut TextEngine,
    labels: &[String],
    font_size: f32,
    window: u32,
) -> Vec<(f32, f32)> {
    let px = font_px(window, font_size);
    let s = window as f32;
    labels
        .iter()
        .map(|label| {
            let (w, h) = text.measure(label, px);
            (w / s, h / s)
        })
        .collect()
}

/// How one choice option is sized (normalised units).
struct ChoiceLabel {
    /// Width shared by every button in the column.
    width: f32,
    button_height: f32,
    font_size: f32,
    text_size: (f32, f32),
}

/// Sizes a choice menu so every option fits: the column widens for long options (up to
/// [`CHOICE_MAX_W`]), then the shared font shrinks (down to [`CHOICE_MIN_FONT`]), and only
/// then do options wrap onto taller buttons.
fn fit_choices(text: &mut TextEngine, options: &[String], window: u32) -> Vec<ChoiceLabel> {
    let s = window as f32;
    let natural = |text: &mut TextEngine, font: f32| -> f32 {
        options
            .iter()
            .map(|o| text.measure(o, font_px(window, font)).0 / s)
            .fold(0.0, f32::max)
    };

    let widest = natural(text, CHOICE_FONT);
    let width = (widest + CHOICE_TEXT_PAD * 2.0).clamp(CHOICE_W, CHOICE_MAX_W);
    let room = width - CHOICE_TEXT_PAD * 2.0;
    let font_size = if widest <= room || widest <= 0.0 {
        CHOICE_FONT
    } else {
        (CHOICE_FONT * room / widest).max(CHOICE_MIN_FONT)
    };

    options
        .iter()
        .map(|option| {
            let (_, h) = text.measure_wrapped(option, font_px(window, font_size), Some(room * s));
            let text_h = h / s;
            ChoiceLabel {
                width,
                button_height: (text_h + CHOICE_TEXT_PAD_Y * 2.0).max(CHOICE_H),
                font_size,
                text_size: (room, text_h),
            }
        })
        .collect()
}

fn text_item(text: &str, b: &LabelBox, font_size: f32, color: Rgba) -> TextItem {
    TextItem {
        text: text.to_string(),
        center: b.center,
        size: b.size,
        font_size,
        align: Align::Center,
        color,
        outline: None,
        marks: None,
    }
}

/// Draws the board of a game.
fn draw_board(
    shapes: Vec<Shape>,
    size: u32,
    outline_scale: f32,
    text: &mut TextEngine,
    sprites: &SpriteResolver,
    overlay: &mut Vec<DrawItem>,
) {
    let s = size as f32;
    for shape in shapes {
        overlay.push(match shape {
            Shape::Rect { area: a, color } => {
                DrawItem::Fill((a.left, a.top, a.right - a.left, a.bottom - a.top), color)
            }
            Shape::Image { path, area: a } => DrawItem::Sprite(SpriteItem::new(
                sprites.asset(path),
                Placement::Stretch { x: a.left, y: a.top, w: a.right - a.left, h: a.bottom - a.top },
            )),
            Shape::Text { text: label, .. } if label.is_empty() => continue,
            Shape::Text { text: label, center, size: font_size, color, outline } => {
                let (w, h) = text.measure(&label, font_px(size, font_size));
                DrawItem::Text(TextItem {
                    text: label,
                    center,
                    size: (w / s + 0.01, h / s),
                    font_size,
                    align: Align::Center,
                    color,
                    outline: outline.map(|c| (c, DIALOGUE_OUTLINE * outline_scale)),
                    marks: None,
                })
            }
        });
    }
}

/// Draws the end of `lines` on a page over the character, the last one at the bottom.
fn draw_log(lines: &[String], size: u32, text: &mut TextEngine, overlay: &mut Vec<DrawItem>) {
    let s = size as f32;
    let (x, y, w, h) = LOG_PAGE;
    overlay.push(DrawItem::Fill((x - 0.006, y - 0.006, w + 0.012, h + 0.012), colors::LOG_BORDER));
    overlay.push(DrawItem::Fill(LOG_PAGE, colors::LOG_PAPER));
    let width = w - LOG_PAD * 2.0;
    let mut bottom = y + h - LOG_PAD;
    let first = overlay.len();
    let mut all_fit = true;
    for line in lines.iter().rev() {
        let line_h = text.measure_wrapped(line, font_px(size, LOG_FONT), Some(width * s)).1 / s;
        if bottom - line_h < y + LOG_PAD {
            all_fit = false;
            break;
        }
        overlay.push(DrawItem::Text(TextItem {
            text: line.clone(),
            center: (x + w / 2.0, bottom - line_h / 2.0),
            size: (width, line_h),
            font_size: LOG_FONT,
            align: if line.starts_with('~') { Align::Center } else { Align::Left },
            color: colors::DIALOGUE_OUTLINE,
            outline: None,
            marks: None,
        }));
        bottom -= line_h + LOG_GAP;
    }
    // The beginning of it all starts at the top.
    let spare = bottom + LOG_GAP - (y + LOG_PAD);
    for item in overlay[first..].iter_mut().filter(|_| all_fit) {
        if let DrawItem::Text(line) = item {
            line.center.1 -= spare;
        }
    }
}

pub fn build_frame(controller: &Controller, ctx: FrameContext<'_>) -> (Frame, HitMap) {
    let stage = controller.stage();
    let size = stage.size.max(1);
    // Outline thickness scales with window size relative to the screen (as originally).
    let outline_scale = size as f32 / stage.display_width.max(1) as f32;
    let popup = controller.popup();
    let hover = |b: &LabelBox| ctx.cursor.is_some_and(|c| b.hit.contains(c));

    let mut overlay = Vec::new();
    let mut hits = HitMap::default();

    // character (dimmed behind an open choice menu or popup) + textbox
    let brightness = if controller.choices().is_some() || popup.is_some() {
        DIMMED_CHARACTER_BRIGHTNESS
    } else {
        1.0
    };
    let mut person = |figure: &Figure, brightness: f32| {
        // One image, like the game's sprites: both body halves and the head, stacked at
        // full size, then scaled.
        let sprites::CharacterSprites { mut layers, lids } = ctx.sprites.character(figure.look);
        let before = figure.before.map(|(look, share)| (ctx.sprites.character(look).layers, share));
        let mut item =
            SpriteItem::new(layers.remove(0).0, Placement::FitWidth { x: figure.x, y: 0.0 })
                .with_layers(layers)
                .with_brightness(brightness);
        item.lids = lids.filter(|_| figure.lids > 0);
        if let Some(lids) = &mut item.lids {
            lids.down = figure.lids;
        }
        item.previous = before;
        item.nudge = figure.nudge;
        item.smear = figure.smear;
        item
    };
    // Side by side, with those who listen a little darker and behind the one who talks.
    let people = controller.figures();
    let alone = people.len() == 1;
    let mut placed: Vec<(bool, Figure)> = people
        .into_iter()
        .map(|figure| (alone || controller.has_the_word(figure.look.character), figure))
        .collect();
    placed.sort_by_key(|(speaks, ..)| *speaks);
    let mut base: Vec<SpriteItem> = placed
        .into_iter()
        .map(|(speaks, figure)| {
            person(&figure, if speaks { brightness } else { brightness * LISTENER_BRIGHTNESS })
        })
        .collect();
    let textbox = SpriteItem::new(
        ctx.sprites.textbox(),
        Placement::FitWidth {
            x: 0.0,
            y: TEXTBOX_Y,
        },
    );
    if controller.board().is_some() {
        draw_board(controller.board_shapes(), size, outline_scale, ctx.text, ctx.sprites, &mut overlay);
        overlay.push(DrawItem::Sprite(textbox));
        if popup.is_none() {
            hits.regions.extend(controller.board_spots().into_iter().map(|(area, i)| (area, Hit::Spot(i))));
        }
    } else {
        base.push(textbox);
    }
    if let Some(lines) = controller.log() {
        draw_log(lines, size, ctx.text, &mut overlay);
    }

    // textbox buttons
    let buttons = controller.buttons();
    let labels: Vec<String> = buttons.iter().map(|b| b.label.clone()).collect();
    let sizes = measure(ctx.text, &labels, BUTTON_FONT, size);
    let shown = layout::visible_buttons(&sizes, ctx.first_button);
    if shown.len() < buttons.len() {
        let arrows = [("<", -1, shown.start > 0), (">", 1, shown.end < buttons.len())];
        for (label, step, enabled) in arrows {
            let b = layout::scroll_arrow(
                measure(ctx.text, &[label.to_string()], BUTTON_FONT, size)[0],
                step > 0,
            );
            let color = match (enabled, popup.is_none() && hover(&b)) {
                (false, _) => colors::BUTTON_DISABLED,
                (true, true) => colors::BUTTON_HOVER,
                (true, false) => colors::BUTTON,
            };
            overlay.push(DrawItem::Text(text_item(label, &b, BUTTON_FONT, color)));
            if popup.is_none() {
                hits.regions.push((b.hit, Hit::ScrollButtons(step)));
            }
        }
    }
    let boxes = layout::button_row(&sizes[shown.clone()]);
    for (button, b) in buttons[shown].iter().zip(&boxes) {
        // buttons don't react while a popup is open
        let hovered = popup.is_none() && hover(b);
        let color = if !button.enabled {
            colors::BUTTON_DISABLED
        } else if hovered {
            colors::BUTTON_HOVER
        } else {
            colors::BUTTON
        };
        overlay.push(DrawItem::Text(text_item(
            &button.label,
            b,
            BUTTON_FONT,
            color,
        )));
        if popup.is_none() {
            hits.regions.push((
                b.hit,
                Hit::Button {
                    action: button.action,
                    enabled: button.enabled,
                },
            ));
        }
    }

    // dialogue, or the text field being edited in its place
    let dialogue_item = |text: String, marks: Option<TextMarks>| {
        DrawItem::Text(TextItem {
            text,
            center: DIALOGUE_CENTER,
            size: DIALOGUE_SIZE,
            font_size: DIALOGUE_FONT,
            align: Align::Left,
            color: Rgba::WHITE,
            outline: Some((colors::DIALOGUE_OUTLINE, DIALOGUE_OUTLINE * outline_scale)),
            marks,
        })
    };
    if let Some(aside) = controller.aside() {
        overlay.push(dialogue_item(aside.visible().to_string(), None));
    } else if let Some(field) = controller.edit_field() {
        let view = &field.view;
        // Long input scrolls: show the 3 lines around the caret that fit above the
        // textbox buttons, with "…" where text is hidden.
        let px = font_px(size, DIALOGUE_FONT);
        let width = DIALOGUE_SIZE.0 * size as f32;
        let max_height = ctx.text.measure("Ag", px).1 * 3.0 + 1.0;
        let (start, end) = layout::visible_window(&view.text, view.caret, |shown| {
            let text = format!("{}{shown}", field.prefix);
            ctx.text.measure_wrapped(&text, px, Some(width)).1 <= max_height
        });
        let lead = if start > 0 { layout::ELLIPSIS } else { "" };
        let tail = if end < view.text.len() { layout::ELLIPSIS } else { "" };
        let base = field.prefix.len() + lead.len();
        let at = |offset: usize| base + offset.clamp(start, end) - start;
        // no caret while a popup has the keyboard
        let marks = controller.is_editing().then(|| TextMarks {
            caret: at(view.caret),
            selection: view.selection.clone().map(|r| at(r.start)..at(r.end)),
            underline: view.composition.clone().map(|r| at(r.start)..at(r.end)),
        });
        overlay.push(dialogue_item(
            format!("{}{lead}{}{tail}", field.prefix, &view.text[start..end]),
            marks,
        ));
    } else {
        let dialogue = controller.dialogue();
        if dialogue.has_text() {
            overlay.push(dialogue_item(dialogue.visible().to_string(), None));
        }
    }

    // choice menu, in front of the character (hidden by the controller while a popup is open)
    if let Some(choice) = controller.choices() {
        let labels = fit_choices(ctx.text, &choice.options, size);
        let heights: Vec<f32> = labels.iter().map(|l| l.button_height).collect();
        let boxes = layout::choice_column(&heights, labels.first().map_or(CHOICE_W, |l| l.width));
        for (i, ((option, label), b)) in choice.options.iter().zip(&labels).zip(&boxes).enumerate()
        {
            let hovered = hover(b);
            overlay.push(DrawItem::Sprite(SpriteItem::new(
                ctx.sprites.choice_button(hovered),
                Placement::Frame {
                    x: b.hit.left,
                    y: b.hit.top,
                    w: b.size.0,
                    h: b.size.1,
                    borders: CHOICE_BORDERS,
                    scale: GAME_PX,
                },
            )));
            overlay.push(DrawItem::Text(TextItem {
                text: option.clone(),
                center: b.center,
                size: label.text_size,
                font_size: label.font_size,
                align: Align::Center,
                color: if hovered {
                    colors::CHOICE_TEXT_HOVER
                } else {
                    colors::CHOICE_TEXT
                },
                outline: None,
                marks: None,
            }));
            hits.regions.push((b.hit, Hit::Choice(i)));
        }
    }

    // popup
    if let Some(popup) = popup {
        overlay.push(DrawItem::Sprite(SpriteItem::new(
            ctx.sprites.popup_frame(),
            Placement::Stretch {
                x: POPUP_X,
                y: POPUP_Y,
                w: POPUP_W,
                h: POPUP_H,
            },
        )));
        // Longer messages get smaller, or they would run into the options.
        let mut font_size = POPUP_MESSAGE_FONT;
        let width = POPUP_MESSAGE_SIZE.0 * size as f32;
        while font_size > POPUP_MESSAGE_MIN_FONT
            && ctx.text.measure_wrapped(&popup.message, font_px(size, font_size), Some(width)).1
                > POPUP_MESSAGE_MAX_H * size as f32
        {
            font_size -= 0.1;
        }
        overlay.push(DrawItem::Text(TextItem {
            text: popup.message.clone(),
            center: POPUP_MESSAGE_CENTER,
            size: POPUP_MESSAGE_SIZE,
            font_size,
            align: Align::Center,
            color: Rgba::BLACK,
            outline: None,
            marks: None,
        }));

        let boxes =
            layout::popup_options(&measure(ctx.text, &popup.options, POPUP_OPTION_FONT, size));
        for (i, (option, b)) in popup.options.iter().zip(&boxes).enumerate() {
            let stroke = if hover(b) {
                colors::POPUP_OPTION_OUTLINE_HOVER
            } else {
                colors::POPUP_OPTION_OUTLINE
            };
            let mut item = text_item(option, b, POPUP_OPTION_FONT, Rgba::WHITE);
            item.outline = Some((stroke, POPUP_OPTION_OUTLINE * outline_scale));
            overlay.push(DrawItem::Text(item));
            hits.regions.push((b.hit, Hit::PopupOption(i)));
        }
    }

    (
        Frame {
            size,
            margin: stage.margin,
            base,
            overlay,
        },
        hits,
    )
}

