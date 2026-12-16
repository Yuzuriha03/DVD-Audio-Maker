//! Selection in the virtual log is expressed in model coordinates, so the
//! endpoint blocks can be recycled without changing the selected text.

use slint::{ComponentHandle, Model, SharedString};
use unicode_segmentation::UnicodeSegmentation;

use crate::{AppWindow, LogMove, LogSelection};

// Slint 1.19 exposes glyph hit testing through its renderer. Keep this
// version-specific bridge here so wrapping, fallback fonts and DPI use
// exactly the same layout as the read-only text displayed in the list.
mod hit_test {
    use super::{AppWindow, ComponentHandle, LogMove, LogSelection, Model};
    use slint::private_unstable_api::re_exports::{
        ItemRc, ItemWeak, LogicalPoint, TextCursorAffinity, TextInput, VRc, WindowInner,
    };
    use std::{cell::RefCell, ops::ControlFlow, rc::Rc};

    pub(super) fn bind(window: &AppWindow) {
        let weak = window.as_weak();
        let last = Rc::new(RefCell::new(ItemWeak::default()));
        let last_hit = Rc::clone(&last);
        window.on_log_hit_test(move |x, y, word| {
            let Some(window) = weak.upgrade() else {
                return LogSelection::default();
            };
            let point = LogicalPoint::new(x, y);
            find_input(&window, &last_hit, |item| {
                locate(&window, item, point, word)
            })
            .unwrap_or(LogSelection {
                anchor_block: -1,
                cursor_block: -1,
                ..Default::default()
            })
        });

        let weak = window.as_weak();
        window.on_extend_log_selection(move |mut range, motion| {
            let Some(window) = weak.upgrade() else {
                return range;
            };
            let target = if window.get_wrap_log() && matches!(motion, LogMove::Up | LogMove::Down) {
                find_input(&window, &last, |item| wrapped_line(item, &range, motion))
            } else {
                None
            };
            let blocks = window.get_log_blocks();
            if let Some((block, offset)) =
                target.or_else(|| super::move_cursor(&blocks, &range, motion))
            {
                range.cursor_block = block;
                range.cursor_offset = offset;
            }
            range
        });
    }

    fn find_input<T>(
        window: &AppWindow,
        last: &RefCell<ItemWeak>,
        inspect: impl Fn(&ItemRc) -> Option<T>,
    ) -> Option<T> {
        if let Some(item) = last.borrow().upgrade()
            && let Some(result) = inspect(&item)
        {
            return Some(result);
        }
        let root = WindowInner::from_pub(window.window()).window_item_rc()?;
        root.visit_descendants(|item| {
            if let Some(result) = inspect(item) {
                last.replace(item.downgrade());
                return ControlFlow::Break(result);
            }
            ControlFlow::Continue(())
        })
    }

    // Soft wraps have no newline in the model. Use the renderer to find the
    // neighbouring visual line, falling back to model coordinates at block edges.
    fn wrapped_line(item: &ItemRc, range: &LogSelection, motion: LogMove) -> Option<(i32, i32)> {
        let input = item.downcast::<TextInput>()?;
        let input = input.as_pin_ref();
        let index = VRc::borrow_pin(item.item_tree()).as_ref().subtree_index();
        if input.single_line()
            || !input.read_only()
            || index != usize::try_from(range.cursor_block).ok()?
            || !item.is_visible()
        {
            return None;
        }
        let adapter = item.window_adapter()?;
        let caret = adapter.renderer().text_input_cursor_rect_for_byte_offset(
            input,
            item,
            usize::try_from(range.cursor_offset).ok()?,
            TextCursorAffinity::NextCharacter,
        );
        let mut target = caret.center();
        target.y += if motion == LogMove::Up {
            -caret.height()
        } else {
            caret.height()
        };
        if target.y < 0.0 || target.y >= item.geometry().height() {
            return None;
        }
        let offset = input.byte_offset_for_position(target, &adapter, item).0;
        Some((range.cursor_block, i32::try_from(offset).ok()?))
    }

    fn locate(
        window: &AppWindow,
        item: &ItemRc,
        point: LogicalPoint,
        word: bool,
    ) -> Option<LogSelection> {
        let input = item.downcast::<TextInput>()?;
        let input = input.as_pin_ref();
        if input.single_line() || !input.read_only() {
            return None;
        }
        let rect = item.geometry();
        let origin = item.map_to_window(rect.origin);
        let relative = point - origin.to_vector();
        if relative.y < 0.0 || !item.is_visible() {
            return None;
        }
        let index = VRc::borrow_pin(item.item_tree()).as_ref().subtree_index();
        let block = i32::try_from(index).ok()?;
        let blocks = window.get_log_blocks();
        let text = blocks.row_data(index)?;
        if text != input.text() {
            return None;
        }
        let adapter = item.window_adapter()?;
        let offset = if relative.y < rect.size.height {
            input.byte_offset_for_position(relative, &adapter, item).0
        } else if index + 1 == blocks.row_count() {
            text.len()
        } else {
            return None;
        };
        let offset = i32::try_from(offset).ok()?;
        let (anchor_offset, cursor_offset) = if word {
            input.set_selection_offsets(&adapter, item, offset, offset);
            input.select_word(&adapter, item);
            let (a, b) = input.selection_anchor_and_cursor();
            (i32::try_from(a).ok()?, i32::try_from(b).ok()?)
        } else {
            (offset, offset)
        };
        Some(LogSelection {
            anchor_block: block,
            anchor_offset,
            cursor_block: block,
            cursor_offset,
        })
    }
}

pub(crate) fn bind(window: &AppWindow) {
    hit_test::bind(window);
    window.on_log_byte_count(|text| i32::try_from(text.len()).unwrap_or(i32::MAX));
}

// Each block boundary represents exactly one newline in the filtered view.
// Only the cursor moves: the anchor may be hundreds of virtual rows away.
fn move_cursor(
    blocks: &impl Model<Data = SharedString>,
    range: &LogSelection,
    motion: LogMove,
) -> Option<(i32, i32)> {
    let index = usize::try_from(range.cursor_block).ok()?;
    let offset = usize::try_from(range.cursor_offset).ok()?;
    let text = blocks.row_data(index)?;
    let (before, after) = text.split_at_checked(offset)?;
    let (block, next) = match motion {
        LogMove::First => (0, 0),
        LogMove::Last => {
            let last = blocks.row_count().checked_sub(1)?;
            (last, blocks.row_data(last)?.len())
        }
        LogMove::Left if before.is_empty() => {
            let prev = index.checked_sub(1)?;
            (prev, blocks.row_data(prev)?.len())
        }
        LogMove::Right if after.is_empty() => {
            blocks.row_data(index + 1)?;
            (index + 1, 0)
        }
        LogMove::Left => (index, before.grapheme_indices(true).next_back()?.0),
        LogMove::Right => (index, offset + after.graphemes(true).next()?.len()),
        LogMove::LineStart => (index, line_start(before)),
        LogMove::LineEnd => (index, offset + after.find('\n').unwrap_or(after.len())),
        LogMove::Up | LogMove::Down => {
            let start = line_start(before);
            let column = before[start..].graphemes(true).count();
            let (row, target) = if motion == LogMove::Up {
                if start > 0 {
                    (index, line_start(&before[..start - 1]))
                } else {
                    let prev = index.checked_sub(1)?;
                    (prev, line_start(&blocks.row_data(prev)?))
                }
            } else if let Some(end) = after.find('\n') {
                (index, offset + end + 1)
            } else {
                (index + 1, 0)
            };
            let target_text = blocks.row_data(row)?;
            let line = target_text.get(target..)?.split('\n').next()?;
            let skip = line
                .grapheme_indices(true)
                .nth(column)
                .map_or(line.len(), |(byte, _)| byte);
            (row, target + skip)
        }
    };
    Some((i32::try_from(block).ok()?, i32::try_from(next).ok()?))
}

fn line_start(before: &str) -> usize {
    before.rfind('\n').map_or(0, |newline| newline + 1)
}

pub(crate) fn selected_text(
    blocks: &impl Model<Data = SharedString>,
    selection: &LogSelection,
) -> Option<String> {
    let anchor = (selection.anchor_block, selection.anchor_offset);
    let cursor = (selection.cursor_block, selection.cursor_offset);
    if anchor == cursor {
        return None;
    }
    let (first, start) = anchor.min(cursor);
    let (last, end) = anchor.max(cursor);
    let first = usize::try_from(first).ok()?;
    let last = usize::try_from(last).ok()?;
    if last >= blocks.row_count() {
        return None;
    }
    let mut result = String::new();
    for index in first..=last {
        let block = blocks.row_data(index)?;
        let lower = if index == first {
            usize::try_from(start).ok()?
        } else {
            result.push('\n');
            0
        };
        let upper = if index == last {
            usize::try_from(end).ok()?
        } else {
            block.len()
        };
        result.push_str(block.as_str().get(lower..upper)?);
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use i_slint_renderer_software::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::{
        LogicalPosition, PhysicalSize, Rgb8Pixel, VecModel,
        platform::{
            self, Key, Platform, PlatformError, PointerEventButton, WindowAdapter, WindowEvent,
        },
        private_unstable_api::re_exports::{TextInput, WindowInner},
    };
    use std::{cell::RefCell, ops::ControlFlow, rc::Rc};

    #[test]
    fn copied_range_includes_offscreen_blocks_and_exact_utf8_endpoints() {
        let blocks = VecModel::from(vec!["a中文".into(), "B\nC".into(), "🎵end".into()]);
        let forward = LogSelection {
            anchor_block: 0,
            anchor_offset: 1,
            cursor_block: 2,
            cursor_offset: 4,
        };
        let reverse = LogSelection {
            anchor_block: 2,
            anchor_offset: 4,
            cursor_block: 0,
            cursor_offset: 1,
        };
        for selection in [forward, reverse] {
            assert_eq!(
                selected_text(&blocks, &selection).as_deref(),
                Some("中文\nB\nC\n🎵")
            );
        }
        let newline = LogSelection {
            anchor_block: 0,
            anchor_offset: 7,
            cursor_block: 1,
            cursor_offset: 0,
        };
        assert_eq!(selected_text(&blocks, &newline).as_deref(), Some("\n"));
        blocks.set_vec(Vec::new());
        assert!(selected_text(&blocks, &newline).is_none());
    }

    #[test]
    fn keyboard_moves_by_grapheme_across_block_boundaries() {
        let blocks = VecModel::from(vec!["中文\ne\u{301}🎵".into(), "🎧Z\nlast".into()]);
        let mut range = LogSelection {
            anchor_offset: 7,
            cursor_offset: 7,
            ..Default::default()
        };
        for (motion, selected) in [
            (LogMove::Right, "e\u{301}"),
            (LogMove::Right, "e\u{301}🎵"),
            (LogMove::Right, "e\u{301}🎵\n"),
            (LogMove::Right, "e\u{301}🎵\n🎧"),
            (LogMove::Up, "e\u{301}"),
            (LogMove::Down, "e\u{301}🎵\n🎧"),
            (LogMove::Left, "e\u{301}🎵\n"),
            (LogMove::Left, "e\u{301}🎵"),
            (LogMove::First, "中文\n"),
            (LogMove::Last, "e\u{301}🎵\n🎧Z\nlast"),
        ] {
            (range.cursor_block, range.cursor_offset) =
                move_cursor(&blocks, &range, motion).unwrap();
            assert_eq!(selected_text(&blocks, &range).as_deref(), Some(selected));
        }
        assert_eq!(move_cursor(&blocks, &range, LogMove::Right), None);
    }

    struct TestPlatform(Rc<MinimalSoftwareWindow>);

    impl Platform for TestPlatform {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
            Ok(self.0.clone())
        }
    }

    fn draw(window: &MinimalSoftwareWindow) {
        platform::update_timers_and_animations();
        window.draw_if_needed(|renderer| {
            let mut pixels = vec![Rgb8Pixel::default(); 1200 * 900];
            renderer.render(&mut pixels, 1200);
        });
    }

    fn block_origin(app: &AppWindow, prefix: &str) -> (LogicalPosition, f32) {
        let root = WindowInner::from_pub(app.window())
            .window_item_rc()
            .unwrap();
        root.visit_descendants(|item| {
            if let Some(input) = item.downcast::<TextInput>()
                && input.as_pin_ref().text().starts_with(prefix)
            {
                let rect = item.geometry();
                let origin = item.map_to_window(rect.origin);
                return ControlFlow::Break((
                    LogicalPosition::new(origin.x, origin.y),
                    rect.size.height,
                ));
            }
            ControlFlow::Continue(())
        })
        .expect("log block must be visible")
    }

    fn drag(window: &slint::Window, from: LogicalPosition, to: LogicalPosition) {
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerPressed {
            position: from,
            button,
        });
        window.dispatch_event(WindowEvent::PointerMoved { position: to });
        window.dispatch_event(WindowEvent::PointerReleased {
            position: to,
            button,
        });
    }

    fn shortcut(window: &slint::Window, modifier: Key, key: impl Into<SharedString>) {
        let keys: [SharedString; 2] = [modifier.into(), key.into()];
        for text in &keys {
            window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        }
        for text in keys.into_iter().rev() {
            window.dispatch_event(WindowEvent::KeyReleased { text });
        }
    }

    fn copy(window: &slint::Window) {
        shortcut(window, Key::Control, "c");
    }

    fn log_window() -> (AppWindow, Rc<MinimalSoftwareWindow>) {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        platform::set_platform(Box::new(TestPlatform(window.clone()))).unwrap();
        let app = AppWindow::new().unwrap();
        app.global::<crate::Theme>().set_animations_enabled(false);
        app.set_active_page(3);
        bind(&app);
        (app, window)
    }

    #[test]
    fn log_stays_at_the_measured_bottom_after_virtual_rows_grow() {
        let (app, window) = log_window();
        let mut logs = crate::logs::LogStore::new();
        app.set_log_blocks(logs.blocks.clone().into());
        app.show().unwrap();
        window.set_size(PhysicalSize::new(1200, 900));
        for batch in [1, 13, 13, 13, 13, 13, 13, 13] {
            for _ in 0..batch {
                logs.push_status("Processing track", false);
            }
            logs.update_view(crate::i18n::Lang::En, true, false, "");
            app.invoke_scroll_log_to_bottom();
            for _ in 0..4 {
                draw(&window);
            }
            assert!((app.invoke_log_max_scroll() - app.invoke_log_scroll_offset()).abs() < 1.0);
        }
        assert!(app.invoke_log_max_scroll() > 0.0);
        app.hide().unwrap();
    }

    #[test]
    fn shift_down_selects_a_visual_line_in_a_wrapped_block() {
        let (app, window) = log_window();
        let text = "this line wraps ".repeat(100);
        let block = SharedString::from(text.as_str());
        app.set_log_blocks(Rc::new(VecModel::from(vec![block])).into());
        app.set_wrap_log(true);
        app.show().unwrap();
        window.set_size(PhysicalSize::new(1200, 900));
        draw(&window);
        let (origin, _) = block_origin(&app, "this line wraps");
        let point = LogicalPosition::new(origin.x + 0.5, origin.y + 4.0);
        drag(app.window(), point, point);
        shortcut(app.window(), Key::Shift, Key::DownArrow);
        draw(&window);
        assert!(app.invoke_log_selection_active());
        app.set_dialog_open(true);
        draw(&window);
        app.set_dialog_open(false);
        draw(&window);
        assert!(app.invoke_log_selection_active());
        let selection = Rc::new(RefCell::new(None));
        app.on_copy_log_selection({
            let selection = Rc::clone(&selection);
            move |range| {
                selection.replace(Some(range));
            }
        });
        copy(app.window());
        let range = selection.take().unwrap();
        let end = usize::try_from(range.cursor_offset).unwrap();
        assert!(end > 0 && end < text.len());
        app.hide().unwrap();
    }

    #[test]
    fn dragging_across_rows_32_and_33_copies_both_directions() {
        let (app, window) = log_window();
        let lines: Vec<_> = (1..=320).map(|i| format!("row {i:03}")).collect();
        let blocks: Vec<SharedString> = lines
            .chunks(32)
            .map(|chunk| chunk.join("\n").into())
            .collect();
        let blocks = Rc::new(VecModel::from(blocks));
        app.set_log_blocks(blocks.clone().into());
        let copied = Rc::new(RefCell::new(None));
        app.on_copy_log_selection({
            let copied = Rc::clone(&copied);
            move |selection| {
                copied.replace(selected_text(blocks.as_ref(), &selection));
            }
        });
        app.show().unwrap();
        window.set_size(PhysicalSize::new(1200, 900));
        draw(&window);
        let (_, height) = block_origin(&app, "row 001");
        app.invoke_set_log_scroll_offset(height - 80.0);
        draw(&window);
        let (boundary, _) = block_origin(&app, "row 033");
        let line = height / 32.0;
        let first = LogicalPosition::new(boundary.x + 0.5, boundary.y - 2.5 * line);
        let last = LogicalPosition::new(boundary.x + 150.0, boundary.y + 2.5 * line);
        for (from, to) in [(first, last), (last, first)] {
            drag(app.window(), from, to);
            draw(&window);
            assert!(app.invoke_log_selection_active());
            copy(app.window());
            assert_eq!(copied.take(), Some(lines[29..35].join("\n")));
            app.invoke_clear_log_selection();
            assert!(!app.invoke_log_selection_active());
        }
        // Place the cursor just before row 33 and select across the virtual
        // boundary in both directions, including the separator.
        let point = LogicalPosition::new(boundary.x + 0.5, boundary.y + 0.5 * line);
        drag(app.window(), point, point);
        for (arrow, expected) in [
            (Key::LeftArrow, Some("\n")),
            (Key::LeftArrow, Some("2\n")),
            (Key::RightArrow, Some("\n")),
            (Key::RightArrow, None),
            (Key::RightArrow, Some("r")),
        ] {
            shortcut(app.window(), Key::Shift, arrow);
            draw(&window);
            copy(app.window());
            assert_eq!(copied.take().as_deref(), expected);
        }
        app.invoke_clear_log_selection();
        app.invoke_set_log_scroll_offset(height - 80.0);
        draw(&window);
        // The first block now leaves the list while the pointer is held.
        let button = PointerEventButton::Left;
        app.window().dispatch_event(WindowEvent::PointerPressed {
            position: first,
            button,
        });
        app.invoke_set_log_scroll_offset(8.0 * height - 80.0);
        draw(&window);
        let (boundary, _) = block_origin(&app, "row 257");
        let position = LogicalPosition::new(boundary.x + 150.0, boundary.y + 2.5 * line);
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        app.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        draw(&window);
        copy(app.window());
        assert_eq!(copied.take(), Some(lines[29..259].join("\n")));
        app.hide().unwrap();
    }
}
