//! Selection in the virtual log is expressed in model coordinates, so the
//! endpoint blocks can be recycled without changing the selected text.

use slint::{ComponentHandle, Model, SharedString};

use crate::{AppWindow, LogSelection};

// Slint 1.19 exposes glyph hit testing through its renderer. Keep this
// version-specific bridge here so wrapping, fallback fonts and DPI use
// exactly the same layout as the read-only text displayed in the list.
mod hit_test {
    use super::{AppWindow, ComponentHandle, LogSelection, Model};
    use slint::private_unstable_api::re_exports::{
        ItemRc, ItemWeak, LogicalPoint, TextInput, VRc, WindowInner,
    };
    use std::{cell::RefCell, ops::ControlFlow};

    pub(super) fn bind(window: &AppWindow) {
        let weak = window.as_weak();
        let last = RefCell::new(ItemWeak::default());
        window.on_log_hit_test(move |x, y, word| {
            let Some(window) = weak.upgrade() else {
                return LogSelection::default();
            };
            let point = LogicalPoint::new(x, y);
            let cached = last.borrow().upgrade();
            if let Some(item) = cached
                && let Some(hit) = locate(&window, &item, point, word)
            {
                return hit;
            }

            let root = WindowInner::from_pub(window.window()).window_item_rc();
            root.and_then(|root| {
                root.visit_descendants(|item| {
                    if let Some(hit) = locate(&window, item, point, word) {
                        last.replace(item.downgrade());
                        return ControlFlow::Break(hit);
                    }
                    ControlFlow::Continue(())
                })
            })
            .unwrap_or(LogSelection {
                anchor_block: -1,
                cursor_block: -1,
                ..Default::default()
            })
        });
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

    fn copy(window: &slint::Window) {
        for key in [Key::Control.into(), SharedString::from("c")] {
            window.dispatch_event(WindowEvent::KeyPressed { text: key });
        }
        for key in [SharedString::from("c"), Key::Control.into()] {
            window.dispatch_event(WindowEvent::KeyReleased { text: key });
        }
    }

    #[test]
    fn dragging_across_rows_32_and_33_copies_both_directions() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        platform::set_platform(Box::new(TestPlatform(window.clone()))).unwrap();
        let app = AppWindow::new().unwrap();
        app.global::<crate::Theme>().set_animations_enabled(false);
        app.set_active_page(3);
        bind(&app);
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
