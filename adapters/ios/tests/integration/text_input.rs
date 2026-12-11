// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use std::{cell::RefCell, ffi::c_void, ops::Range, rc::Rc};

use accesskit::{
    Action, ActionData, ActionRequest, Color, Node, NodeId, Rect, Role, TextDecoration,
    TextDecorationStyle, TextDirection, TextSelection, TreeId, TreeInfo, TreeUpdate,
};
use accesskit_ios::{Adapter, TextPosition, TextRange};
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObjectProtocol, ProtocolObject};
use objc2::{ProtocolType, msg_send, msg_send_id};
use objc2_foundation::{
    CGPoint, CGRect, CGSize, NSArray, NSAttributedString, NSAttributedStringKey,
    NSComparisonResult, NSInteger, NSObject, NSString,
};
use objc2_ui_kit::{
    NSFontAttributeName, NSForegroundColorAttributeName, NSUnderlineStyleAttributeName,
    UIAccessibilitySpeechAttributeLanguage, UIFont, UIFontDescriptorSymbolicTraits, UIKeyInput,
    UITextField, UITextGranularity, UITextInput, UITextInputStringTokenizer, UITextInputTokenizer,
    UITextInputTraits, UITextLayoutDirection, UITextPosition, UITextRange, UITextSelectionRect,
    UITextStorageDirection, UIView, UIWindow,
};

use crate::harness::{Test, tests};
use crate::util::*;

pub const TESTS: &[Test] = tests![
    text_is_indexed_in_utf16_code_units,
    text_in_out_of_bounds_range_is_none,
    text_in_foreign_range_is_none,
    has_text_follows_the_tree,
    positions_offset_within_the_text,
    positions_offset_in_utf16_code_units,
    nil_positions_and_ranges_are_ignored,
    moving_left_or_right_steps_over_emoji,
    character_ranges_cover_emoji,
    selection_follows_the_tree,
    selecting_a_range_asks_the_application,
    passwords_are_secure_text_entries,
    activating_an_input_that_is_not_edited_clicks_it,
    lines_follow_the_text_runs,
    positions_move_between_lines,
    inactive_rects_follow_the_text_runs,
    inactive_positions_follow_points,
    the_view_answers_while_editing,
    the_edited_view_has_the_lines_of_its_node,
    focus_is_redirected_to_the_edited_input,
    focus_is_not_redirected_to_the_input_voiceover_is_on,
    the_edited_input_can_be_set_before_activation,
    the_element_is_replaced_when_the_input_becomes_read_only,
    styled_runs_have_attributes,
    underlined_text_has_a_font,
    bold_runs_only_differ_by_their_weight,
    unknown_font_families_are_not_substituted,
    bold_and_italic_are_kept_when_the_family_lacks_the_face,
    the_family_is_kept_when_it_has_the_face,
    text_without_attributes_has_no_attributed_value,
    passwords_have_no_attributed_value,
    attributes_of_the_edited_input_are_available,
];

const INPUT: NodeId = NodeId(0);
const RUN: NodeId = NodeId(1);

fn input(role: Role, text: &str, character_selection: Option<Range<usize>>) -> TreeUpdate {
    let mut input = Node::new(role);
    input.set_children(vec![RUN]);
    input.add_action(Action::Focus);
    input.add_action(Action::Click);
    input.add_action(Action::SetTextSelection);
    if let Some(selection) = character_selection {
        let position = |character_index| accesskit::TextPosition {
            node: RUN,
            character_index,
        };
        input.set_text_selection(TextSelection {
            anchor: position(selection.start),
            focus: position(selection.end),
        });
    }
    let mut run = Node::new(Role::TextRun);
    run.set_value(text);
    run.set_character_lengths(text.chars().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
    TreeUpdate {
        nodes: vec![(INPUT, input), (RUN, run)],
        tree: Some(TreeInfo::new(INPUT)),
        tree_id: TreeId::ROOT,
        focus: INPUT,
    }
}

fn read_only_input(text: &str) -> TreeUpdate {
    let mut update = input(Role::TextInput, text, None);
    update.nodes[0].1.set_read_only();
    update
}

const CHARACTER_WIDTH: f64 = 10.0;
const LINE_HEIGHT: f64 = 20.0;
const TEXT_X: f64 = 10.0;

/// A multiline input with a text run per line, each character
/// `CHARACTER_WIDTH` wide.
fn laid_out_input(lines: &[&str]) -> TreeUpdate {
    let run_ids = (1..=lines.len() as u64).map(NodeId);
    let mut input = Node::new(Role::MultilineTextInput);
    input.set_bounds(Rect::new(0.0, 0.0, 200.0, LINE_HEIGHT * lines.len() as f64));
    input.set_children(run_ids.clone().collect::<Vec<_>>());
    let mut nodes = vec![(INPUT, input)];
    for ((index, text), id) in lines.iter().enumerate().zip(run_ids) {
        let y0 = index as f64 * LINE_HEIGHT;
        let mut run = Node::new(Role::TextRun);
        run.set_bounds(Rect::new(
            TEXT_X,
            y0,
            TEXT_X + text.chars().count() as f64 * CHARACTER_WIDTH,
            y0 + LINE_HEIGHT,
        ));
        run.set_text_direction(TextDirection::LeftToRight);
        run.set_value(*text);
        run.set_character_lengths(text.chars().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
        run.set_character_positions(
            (0..text.chars().count())
                .map(|i| i as f32 * CHARACTER_WIDTH as f32)
                .collect::<Vec<_>>(),
        );
        run.set_character_widths(vec![CHARACTER_WIDTH as f32; text.chars().count()]);
        nodes.push((id, run));
    }
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(INPUT)),
        tree_id: TreeId::ROOT,
        focus: INPUT,
    }
}

struct Fixture {
    adapter: Adapter,
    actions: Rc<RefCell<Vec<ActionRequest>>>,
    view: Retained<UIView>,
}

impl Fixture {
    fn new(update: TreeUpdate) -> Self {
        let view = new_view();
        let actions = Rc::default();
        let adapter = unsafe {
            Adapter::new(
                Retained::as_ptr(&view) as *mut c_void,
                InitialTree(Some(update)),
                RecordedActions(Rc::clone(&actions)),
                NoDeactivation,
            )
        };
        Self {
            adapter,
            actions,
            view,
        }
    }

    fn update(&self, update: TreeUpdate) {
        let _ = self.adapter.update_if_active(|| update);
    }

    fn element(&self) -> Retained<NSObject> {
        let elements: Retained<NSArray<NSObject>> =
            unsafe { Retained::retain(self.adapter.accessibility_elements()) }.unwrap();
        unsafe { elements.firstObject() }.unwrap()
    }

    fn edit(&self, view: &UITextField) {
        unsafe {
            self.adapter.set_text_input_view(
                view as *const UITextField as *mut c_void,
                INPUT,
                TreeId::ROOT,
            )
        };
    }

    fn in_window(&self) -> (Retained<UIWindow>, f64) {
        (in_window(&self.view), self.view.contentScaleFactor())
    }

    fn text_input(&self) -> Retained<ProtocolObject<dyn UITextInput>> {
        let element = self.element();
        assert!(is_text_input(&element));
        unsafe { Retained::cast(element) }
    }
}

fn is_text_input(element: &NSObject) -> bool {
    element.conformsToProtocol(<dyn UITextInput>::protocol().unwrap())
}

fn whole_text(input: &ProtocolObject<dyn UITextInput>) -> String {
    unsafe {
        let range = input
            .textRangeFromPosition_toPosition(&input.beginningOfDocument(), &input.endOfDocument())
            .unwrap();
        input.textInRange(&range).unwrap().to_string()
    }
}

fn line_at(
    tokenizer: &ProtocolObject<dyn UITextInputTokenizer>,
    index: usize,
    direction: UITextStorageDirection,
) -> Option<Range<usize>> {
    unsafe {
        let position = TextPosition::new(mtm(), index);
        tokenizer
            .rangeEnclosingPosition_withGranularity_inDirection(
                &position,
                UITextGranularity::Line,
                direction.0,
            )
            .and_then(|range| TextRange::range(&range))
    }
}

fn rect(x: f64, y: f64, width: f64, scale: f64) -> CGRect {
    CGRect::new(
        CGPoint::new(x / scale, y / scale),
        CGSize::new(width / scale, LINE_HEIGHT / scale),
    )
}

fn text_is_indexed_in_utf16_code_units() {
    let fixture = Fixture::new(input(Role::TextInput, "a😀b", None));
    let input = fixture.text_input();
    let range = TextRange::new(mtm(), 1..3);
    assert_eq!(
        unsafe { input.textInRange(&range) }.unwrap().to_string(),
        "😀"
    );
    assert_eq!(
        TextPosition::index(&*unsafe { input.endOfDocument() }),
        Some(4)
    );
}

fn text_in_out_of_bounds_range_is_none() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let range = TextRange::new(mtm(), 3..10);
    assert!(unsafe { fixture.text_input().textInRange(&range) }.is_none());
}

fn text_in_foreign_range_is_none() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let range = unsafe { UITextRange::new(mtm()) };
    assert!(unsafe { fixture.text_input().textInRange(&range) }.is_none());
}

fn has_text_follows_the_tree() {
    let fixture = Fixture::new(input(Role::TextInput, "", None));
    assert!(!unsafe { fixture.text_input().hasText() });
    fixture.update(input(Role::TextInput, "a", None));
    assert!(unsafe { fixture.text_input().hasText() });
}

fn positions_offset_within_the_text() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let input = fixture.text_input();
    unsafe {
        let start = input.beginningOfDocument();
        let position = input.positionFromPosition_offset(&start, 5).unwrap();
        assert_eq!(TextPosition::index(&position), Some(5));
        assert_eq!(input.offsetFromPosition_toPosition(&position, &start), -5);
        assert_eq!(
            input.comparePosition_toPosition(&start, &position),
            NSComparisonResult::Ascending
        );
    }
}

fn positions_offset_in_utf16_code_units() {
    let fixture = Fixture::new(input(Role::TextInput, "a😀b", None));
    let input = fixture.text_input();
    let offset = |index, offset| unsafe {
        let position = TextPosition::new(mtm(), index);
        input
            .positionFromPosition_offset(&position, offset)
            .and_then(|position| TextPosition::index(&position))
    };
    assert_eq!(offset(1, 1), Some(2));
    assert_eq!(offset(3, -1), Some(2));
    assert_eq!(offset(0, 4), Some(4));
    assert_eq!(offset(0, 5), None);
    assert_eq!(offset(4, -5), None);
}

fn nil_positions_and_ranges_are_ignored() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let element = fixture.element();
    let start = unsafe { fixture.text_input().beginningOfDocument() };
    let (no_position, no_range) = (None::<&UITextPosition>, None::<&UITextRange>);
    unsafe {
        let text: Option<Retained<NSString>> = msg_send_id![&*element, textInRange: no_range];
        assert!(text.is_none());
        let position: Option<Retained<UITextPosition>> =
            msg_send_id![&*element, positionFromPosition: no_position, offset: 1 as NSInteger];
        assert!(position.is_none());
        let range: Option<Retained<UITextRange>> =
            msg_send_id![&*element, textRangeFromPosition: &*start, toPosition: no_position];
        assert!(range.is_none());
        let offset: NSInteger =
            msg_send![&*element, offsetFromPosition: no_position, toPosition: &*start];
        assert_eq!(offset, 0);
    }
}

fn moving_left_or_right_steps_over_emoji() {
    let fixture = Fixture::new(input(Role::TextInput, "a😀b", None));
    let input = fixture.text_input();
    let step = |index, direction| unsafe {
        let position = TextPosition::new(mtm(), index);
        input
            .positionFromPosition_inDirection_offset(&position, direction, 1)
            .and_then(|position| TextPosition::index(&position))
    };
    assert_eq!(step(1, UITextLayoutDirection::Right), Some(3));
    assert_eq!(step(3, UITextLayoutDirection::Left), Some(1));
}

fn character_ranges_cover_emoji() {
    let fixture = Fixture::new(input(Role::TextInput, "a😀b", None));
    let input = fixture.text_input();
    let extend = |index, direction| unsafe {
        let position = TextPosition::new(mtm(), index);
        input
            .characterRangeByExtendingPosition_inDirection(&position, direction)
            .and_then(|range| TextRange::range(&range))
    };
    assert_eq!(extend(1, UITextLayoutDirection::Right), Some(1..3));
    assert_eq!(extend(3, UITextLayoutDirection::Left), Some(1..3));
    assert_eq!(extend(4, UITextLayoutDirection::Right), Some(4..4));
}

fn selection_follows_the_tree() {
    let fixture = Fixture::new(input(Role::TextInput, "a😀b", Some(1..2)));
    let range = unsafe { fixture.text_input().selectedTextRange() }.unwrap();
    assert_eq!(TextRange::range(&range), Some(1..3));
    fixture.update(input(Role::TextInput, "a😀b", None));
    assert!(unsafe { fixture.text_input().selectedTextRange() }.is_none());
}

fn selecting_a_range_asks_the_application() {
    let fixture = Fixture::new(input(Role::TextInput, "a😀b", None));
    let range = TextRange::new(mtm(), 1..3);
    unsafe { fixture.text_input().setSelectedTextRange(Some(&range)) };
    let actions = fixture.actions.borrow();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].action, Action::SetTextSelection);
    let Some(ActionData::SetTextSelection(selection)) = &actions[0].data else {
        panic!("no selection in {:?}", actions[0]);
    };
    let position = |position: accesskit::TextPosition| (position.node, position.character_index);
    assert_eq!(position(selection.anchor), (RUN, 1));
    assert_eq!(position(selection.focus), (RUN, 2));
}

fn passwords_are_secure_text_entries() {
    let is_secure = |role| {
        let fixture = Fixture::new(input(role, "secret", None));
        let element = fixture.element();
        let traits: &ProtocolObject<dyn UITextInputTraits> =
            unsafe { &*(&*element as *const NSObject).cast() };
        unsafe { traits.isSecureTextEntry() }
    };
    assert!(!is_secure(Role::TextInput));
    assert!(is_secure(Role::PasswordInput));
}

fn activating_an_input_that_is_not_edited_clicks_it() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let handled: Bool = unsafe { msg_send![&*fixture.element(), accessibilityActivate] };
    assert!(handled.as_bool());
    let actions = fixture.actions.borrow();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].action, Action::Click);
    assert_eq!(actions[0].target_node, INPUT);
}

fn lines_follow_the_text_runs() {
    let fixture = Fixture::new(laid_out_input(&["first line\n", "hello ", "world"]));
    let tokenizer = unsafe { fixture.text_input().tokenizer() };
    let line = |index, direction| line_at(&tokenizer, index, direction);
    let (forward, backward) = (
        UITextStorageDirection::Forward,
        UITextStorageDirection::Backward,
    );
    assert_eq!(line(0, forward), Some(0..10));
    assert_eq!(line(10, forward), Some(0..10));
    assert_eq!(line(11, backward), Some(0..10));
    assert_eq!(line(11, forward), Some(11..17));
    assert_eq!(line(17, backward), Some(11..17));
    assert_eq!(line(17, forward), Some(17..22));
    assert_eq!(line(22, backward), Some(17..22));
    assert_eq!(line(22, forward), None);
    assert_eq!(line(0, backward), None);
}

fn positions_move_between_lines() {
    let fixture = Fixture::new(laid_out_input(&["hello ", "hi"]));
    let (_window, _) = fixture.in_window();
    let input = fixture.text_input();
    let moved = |index, direction, offset| unsafe {
        let position = TextPosition::new(mtm(), index);
        input
            .positionFromPosition_inDirection_offset(&position, direction, offset)
            .and_then(|position| TextPosition::index(&position))
    };
    let (up, down) = (UITextLayoutDirection::Up, UITextLayoutDirection::Down);
    assert_eq!(moved(1, down, 1), Some(7));
    assert_eq!(moved(7, up, 1), Some(1));
    assert_eq!(moved(5, down, 1), Some(8));
    assert_eq!(moved(1, down, 2), Some(8));
    assert_eq!(moved(7, up, 2), Some(0));
    assert_eq!(moved(1, UITextLayoutDirection::Right, 2), Some(3));
    let extended = unsafe {
        input
            .characterRangeByExtendingPosition_inDirection(&TextPosition::new(mtm(), 7), up)
            .and_then(|range| TextRange::range(&range))
    };
    assert_eq!(extended, Some(1..7));
}

fn inactive_rects_follow_the_text_runs() {
    let fixture = Fixture::new(laid_out_input(&["hello ", "world"]));
    let (_window, scale) = fixture.in_window();
    let input = fixture.text_input();
    let (w, h) = (CHARACTER_WIDTH, LINE_HEIGHT);
    unsafe {
        let caret = input.caretRectForPosition(&TextPosition::new(mtm(), 2));
        assert_eq!(caret, rect(TEXT_X + 2.0 * w, 0.0, 0.0, scale));
        let range = TextRange::new(mtm(), 1..8);
        assert_eq!(
            input.firstRectForRange(&range),
            rect(TEXT_X + w, 0.0, 5.0 * w, scale)
        );
        let rects = input.selectionRectsForRange(&range);
        assert_eq!(rects.count(), 2);
        let line = |index| {
            let rect: Retained<UITextSelectionRect> = rects.objectAtIndex(index);
            (rect.rect(), rect.containsStart(), rect.containsEnd())
        };
        assert_eq!(
            line(0),
            (rect(TEXT_X + w, 0.0, 5.0 * w, scale), true, false)
        );
        assert_eq!(line(1), (rect(TEXT_X, h, 2.0 * w, scale), false, true));
    }
}

fn inactive_positions_follow_points() {
    let fixture = Fixture::new(laid_out_input(&["hello ", "world"]));
    let (_window, scale) = fixture.in_window();
    let input = fixture.text_input();
    let point = |x: f64, y: f64| CGPoint::new(x / scale, y / scale);
    let index = |position: Option<Retained<UITextPosition>>| {
        position.and_then(|position| TextPosition::index(&position))
    };
    let (w, h) = (CHARACTER_WIDTH, LINE_HEIGHT);
    unsafe {
        let on_first_line = point(TEXT_X + 2.5 * w, 0.5 * h);
        assert_eq!(index(input.closestPositionToPoint(on_first_line)), Some(2));
        let on_second_line = point(TEXT_X + 1.5 * w, 1.5 * h);
        assert_eq!(index(input.closestPositionToPoint(on_second_line)), Some(7));
        let range = TextRange::new(mtm(), 0..1);
        assert_eq!(
            index(input.closestPositionToPoint_withinRange(on_first_line, &range)),
            Some(1)
        );
        let character = input.characterRangeAtPoint(on_first_line);
        assert_eq!(
            character.and_then(|range| TextRange::range(&range)),
            Some(2..3)
        );
    }
}

fn the_view_answers_while_editing() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let view = unsafe { UITextField::new(mtm()) };
    unsafe { view.setText(Some(&NSString::from_str("typed"))) };
    fixture.edit(&view);
    // `UITextField` doesn't use `TextPosition`, which is fine as long as the
    // positions given out before editing aren't passed to it.
    assert_eq!(whole_text(&fixture.text_input()), "typed");
    fixture.adapter.clear_text_input_view();
    assert_eq!(whole_text(&fixture.text_input()), "hello");
}

fn the_edited_view_has_the_lines_of_its_node() {
    let fixture = Fixture::new(laid_out_input(&["hello ", "world"]));
    let _ = fixture.element();
    let view = unsafe { UITextField::new(mtm()) };
    let tokenizer = unsafe {
        fixture
            .adapter
            .text_tokenizer(Retained::as_ptr(&view) as *mut c_void)
    };
    let tokenizer: &UITextInputStringTokenizer = &tokenizer;
    let tokenizer = ProtocolObject::from_ref(tokenizer);
    let forward = UITextStorageDirection::Forward;
    assert_eq!(line_at(tokenizer, 7, forward), None);
    fixture.edit(&view);
    assert_eq!(line_at(tokenizer, 7, forward), Some(6..11));
    fixture.adapter.clear_text_input_view();
    assert_eq!(line_at(tokenizer, 7, forward), None);
}

fn focus_is_redirected_to_the_edited_input() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let _ = fixture.element();
    assert!(fixture.adapter.redirect_accessibility_focus().is_none());
    let view = unsafe { UITextField::new(mtm()) };
    fixture.edit(&view);
    assert!(fixture.adapter.redirect_accessibility_focus().is_some());
    fixture.adapter.clear_text_input_view();
    assert!(fixture.adapter.redirect_accessibility_focus().is_none());
}

fn focus_is_not_redirected_to_the_input_voiceover_is_on() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let view = unsafe { UITextField::new(mtm()) };
    fixture.edit(&view);
    let _: () = unsafe { msg_send![&*fixture.element(), accessibilityElementDidBecomeFocused] };
    assert!(fixture.adapter.redirect_accessibility_focus().is_none());
}

fn the_edited_input_can_be_set_before_activation() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let view = unsafe { UITextField::new(mtm()) };
    fixture.edit(&view);
    assert!(fixture.adapter.redirect_accessibility_focus().is_none());
    let _ = fixture.element();
    assert!(fixture.adapter.redirect_accessibility_focus().is_some());
}

fn the_element_is_replaced_when_the_input_becomes_read_only() {
    let fixture = Fixture::new(input(Role::TextInput, "hello", None));
    let editable = fixture.element();
    fixture.update(read_only_input("hello"));
    let read_only = fixture.element();
    assert!(!is_text_input(&read_only));
    assert!(!read_only.isEqual(&editable));
    fixture.update(input(Role::TextInput, "hello", None));
    assert!(is_text_input(&fixture.element()));
}

const BLACK: Color = Color {
    red: 0,
    green: 0,
    blue: 0,
    alpha: 255,
};
const UNDERLINE: TextDecoration = TextDecoration {
    style: TextDecorationStyle::Solid,
    color: BLACK,
};

fn input_with_styled_second_line(style: impl FnOnce(&mut Node)) -> TreeUpdate {
    let mut update = laid_out_input(&["plain\n", "styled"]);
    style(&mut update.nodes[2].1);
    update
}

fn attributed_value(element: &NSObject) -> Option<Retained<NSAttributedString>> {
    unsafe { msg_send_id![element, accessibilityAttributedValue] }
}

fn attribute(
    text: &NSAttributedString,
    index: usize,
    key: &NSAttributedStringKey,
) -> Option<Retained<NSObject>> {
    unsafe {
        let attributes = text.attributesAtIndex_effectiveRange(index, std::ptr::null_mut());
        attributes
            .objectForKey(key)
            .map(|attribute| Retained::cast(attribute))
    }
}

fn plain_and_styled_fonts(style: impl FnOnce(&mut Node)) -> (Retained<UIFont>, Retained<UIFont>) {
    let text =
        attributed_value(&Fixture::new(input_with_styled_second_line(style)).element()).unwrap();
    let font =
        |index| unsafe { Retained::cast(attribute(&text, index, NSFontAttributeName).unwrap()) };
    (font(0), font(6))
}

fn styled_runs_have_attributes() {
    let fixture = Fixture::new(input_with_styled_second_line(|run| {
        run.set_foreground_color(BLACK);
        run.set_language("fr");
    }));
    let text = attributed_value(&fixture.element()).unwrap();
    assert_eq!(text.string().to_string(), "plain\nstyled");
    for key in unsafe {
        [
            NSForegroundColorAttributeName,
            UIAccessibilitySpeechAttributeLanguage,
        ]
    } {
        assert!(attribute(&text, 5, key).is_none());
        assert!(attribute(&text, 6, key).is_some());
    }

    let (_, font) = plain_and_styled_fonts(|run| {
        run.set_font_weight(700.0);
        run.set_italic();
        run.set_font_size(32.0);
        run.set_font_family("Courier New");
    });
    unsafe {
        let traits = font.fontDescriptor().symbolicTraits();
        assert!(traits.contains(
            UIFontDescriptorSymbolicTraits::UIFontDescriptorTraitBold
                | UIFontDescriptorSymbolicTraits::UIFontDescriptorTraitItalic
        ));
        assert_eq!(font.pointSize(), 32.0);
        assert_eq!(font.familyName().to_string(), "Courier New");
    }
}

fn underlined_text_has_a_font() {
    let fixture = Fixture::new(input_with_styled_second_line(|run| {
        run.set_underline(UNDERLINE)
    }));
    let text = attributed_value(&fixture.element()).unwrap();
    unsafe {
        assert!(attribute(&text, 6, NSUnderlineStyleAttributeName).is_some());
        assert!(attribute(&text, 6, NSFontAttributeName).is_some());
    }
}

fn bold_runs_only_differ_by_their_weight() {
    let (plain, bold) = plain_and_styled_fonts(|run| run.set_font_weight(700.0));
    let is_bold = |font: &UIFont| unsafe {
        font.fontDescriptor()
            .symbolicTraits()
            .contains(UIFontDescriptorSymbolicTraits::UIFontDescriptorTraitBold)
    };
    assert!(!is_bold(&plain));
    assert!(is_bold(&bold));
    unsafe {
        assert_eq!(plain.familyName(), bold.familyName());
        assert_eq!(plain.pointSize(), bold.pointSize());
    }
}

fn unknown_font_families_are_not_substituted() {
    let (plain, unknown) = plain_and_styled_fonts(|run| {
        run.set_font_family("No Such Family");
        run.set_italic();
    });
    unsafe { assert_eq!(unknown.familyName(), plain.familyName()) };
}

fn bold_italic_font(family: &str) -> Retained<UIFont> {
    let (_, font) = plain_and_styled_fonts(|run| {
        run.set_font_weight(700.0);
        run.set_italic();
        run.set_font_family(family);
    });
    let traits = unsafe { font.fontDescriptor().symbolicTraits() };
    assert!(traits.contains(
        UIFontDescriptorSymbolicTraits::UIFontDescriptorTraitBold
            | UIFontDescriptorSymbolicTraits::UIFontDescriptorTraitItalic
    ));
    font
}

fn bold_and_italic_are_kept_when_the_family_lacks_the_face() {
    for family in ["Futura", "PingFang SC"] {
        bold_italic_font(family);
    }
}

fn the_family_is_kept_when_it_has_the_face() {
    let family = "Avenir Next Condensed";
    let font = bold_italic_font(family);
    assert_eq!(unsafe { font.familyName() }.to_string(), family);
}

fn text_without_attributes_has_no_attributed_value() {
    let fixture = Fixture::new(input_with_styled_second_line(|_| ()));
    assert!(attributed_value(&fixture.element()).is_none());
}

fn passwords_have_no_attributed_value() {
    let mut update = input(Role::PasswordInput, "secret", None);
    update.nodes[1].1.set_italic();
    assert!(attributed_value(&Fixture::new(update).element()).is_none());
}

fn attributes_of_the_edited_input_are_available() {
    let fixture = Fixture::new(input_with_styled_second_line(|run| run.set_italic()));
    let _ = fixture.element();
    assert!(fixture.adapter.edited_attributed_text().is_none());
    let view = unsafe { UITextField::new(mtm()) };
    fixture.edit(&view);
    let text = fixture.adapter.edited_attributed_text().unwrap();
    assert_eq!(text.string().to_string(), "plain\nstyled");
}
