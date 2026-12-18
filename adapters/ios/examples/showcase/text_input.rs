//! The view that the keyboard types into. Like Flutter's
//! `FlutterTextInputView`, it's hidden from VoiceOver, which should only see
//! the element of the text input.

use example_common::{
    Key, KeyEvent, KeyState, Modifiers,
    widgets::{ImeEdit, InputType, TextInputInfo, TextLayout},
};
use objc2::{
    ClassType, DeclaredClass, declare_class, msg_send, msg_send_id,
    mutability::MainThreadOnly,
    rc::{Retained, WeakId},
    runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject, Sel},
    sel,
};
use objc2_foundation::{
    CGPoint, CGRect, CGSize, MainThreadMarker, NSArray, NSAttributedString, NSAttributedStringKey,
    NSComparisonResult, NSDictionary, NSInteger, NSRange, NSString,
};
use objc2_ui_kit::{
    NSWritingDirection, UIKeyInput, UIKeyboardType, UIResponder, UIReturnKeyType,
    UITextAutocapitalizationType, UITextAutocorrectionType, UITextInput, UITextInputDelegate,
    UITextInputTokenizer, UITextInputTraits, UITextLayoutDirection, UITextPosition, UITextRange,
    UITextSelectionRect, UITextStorageDirection, UIView,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    ffi::c_void,
    ops::Range,
    ptr::null_mut,
};

use super::ContentView;
use accesskit::{NodeId, Point, Rect, TreeId};
use accesskit_ios::{Adapter, TextPosition, TextRange, TextSelectionRect, TextTokenizer};

pub(crate) struct TextInputViewIvars {
    content_view: WeakId<ContentView>,
    input_delegate: RefCell<Option<Retained<ProtocolObject<dyn UITextInputDelegate>>>>,
    tokenizer: OnceCell<Retained<TextTokenizer>>,
    /// Like Flutter's `FlutterTextInputView`, answer from a copy, so that the
    /// input system can be told about a change before it's made. It keeps
    /// editing this input even once another widget is focused.
    reported: RefCell<Option<TextInputInfo>>,
    deleted_character: RefCell<Option<Vec<u16>>>,
    accessibility_enabled: Cell<bool>,
}

/// Following Flutter, this keeps VoiceOver from focusing the view while the
/// accessibility tree is updated as editing starts.
const ACCESSIBILITY_ENABLING_DELAY: f64 = 0.5;

const PASSWORD_MASK: &str = "\u{2022}";

declare_class!(
    pub(crate) struct TextInputView;

    unsafe impl ClassType for TextInputView {
        #[inherits(UIResponder, NSObject)]
        type Super = UIView;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitExampleTextInputView";
    }

    impl DeclaredClass for TextInputView {
        type Ivars = TextInputViewIvars;
    }

    unsafe impl NSObjectProtocol for TextInputView {}

    unsafe impl TextInputView {
        #[method(canBecomeFirstResponder)]
        fn can_become_first_responder(&self) -> bool {
            true
        }

        // Like Flutter's `FlutterTextInputView`, editing ends however the
        // keyboard goes away, for example when VoiceOver dismisses it. The
        // input system finishes its last edits while resigning.
        #[method(resignFirstResponder)]
        fn resign_first_responder(&self) -> bool {
            let resigned: bool = unsafe { msg_send![super(self), resignFirstResponder] };
            if resigned {
                self.disable_accessibility();
                self.set_edited_node(None);
                *self.ivars().reported.borrow_mut() = None;
                *self.ivars().deleted_character.borrow_mut() = None;
            }
            resigned
        }

        // Though hidden, this view is what assistive technologies read while
        // it edits.
        #[method_id(accessibilityValue)]
        fn accessibility_value(&self) -> Option<Retained<NSString>> {
            if self.input_type() == Some(InputType::Password) {
                Some(NSString::from_str(&PASSWORD_MASK.repeat(self.utf16_len())))
            } else {
                unsafe { msg_send_id![super(self), accessibilityValue] }
            }
        }

        #[method_id(accessibilityAttributedValue)]
        fn accessibility_attributed_value(&self) -> Option<Retained<NSAttributedString>> {
            self.attributed_text()
        }

        #[method(accessibilityElementsHidden)]
        fn accessibility_elements_hidden(&self) -> bool {
            !self.ivars().accessibility_enabled.get()
        }

        #[method(enableAccessibility)]
        fn enable_accessibility(&self) {
            if unsafe { self.isFirstResponder() } {
                self.ivars().accessibility_enabled.set(true);
            }
        }

        // Like `UITextField`, the selection changes before these return, so
        // VoiceOver can announce it.

        #[method(select:)]
        fn select(&self, _sender: Option<&AnyObject>) {
            if let Some(word) = self.input().and_then(|input| word_at_caret(&input)) {
                self.set_selection(word);
            }
        }

        #[method(selectAll:)]
        fn select_all(&self, _sender: Option<&AnyObject>) {
            self.set_selection(0..self.utf16_len());
        }

        #[method(canPerformAction:withSender:)]
        fn can_perform_action(&self, action: Sel, sender: Option<&AnyObject>) -> bool {
            let input = self.input();
            if action == sel!(select:) {
                input.is_some_and(|input| {
                    utf16_selection(&input).is_empty() && word_at_caret(&input).is_some()
                })
            } else if action == sel!(selectAll:) {
                input.is_some_and(|input| utf16_selection(&input) != (0..utf16(&input.text).len()))
                    && self.utf16_len() > 0
            } else {
                unsafe { msg_send![super(self), canPerformAction: action, withSender: sender] }
            }
        }

        // VoiceOver should be on the element of the text input instead. The
        // element also forwards this when VoiceOver lands on it, in which
        // case VoiceOver isn't actually here.
        #[method(accessibilityElementDidBecomeFocused)]
        fn accessibility_element_did_become_focused(&self) {
            let is_focused: bool = unsafe { msg_send![self, accessibilityElementIsFocused] };
            let content_view = self
                .ivars()
                .content_view
                .load()
                .filter(|_| is_focused);
            let Some(content_view) = content_view else {
                return;
            };
            let events = content_view
                .ivars()
                .adapter
                .borrow()
                .as_ref()
                .and_then(Adapter::redirect_accessibility_focus);
            if let Some(events) = events {
                events.raise();
            }
        }
    }

    unsafe impl UITextInputTraits for TextInputView {
        #[method(keyboardType)]
        fn keyboard_type(&self) -> UIKeyboardType {
            match self.input_type() {
                Some(InputType::Email) => UIKeyboardType::EmailAddress,
                _ => UIKeyboardType::Default,
            }
        }

        #[method(isSecureTextEntry)]
        fn is_secure_text_entry(&self) -> bool {
            self.input_type() == Some(InputType::Password)
        }

        #[method(autocapitalizationType)]
        fn autocapitalization_type(&self) -> UITextAutocapitalizationType {
            match self.input_type() {
                Some(InputType::Email | InputType::Password) => {
                    UITextAutocapitalizationType::None
                }
                _ => UITextAutocapitalizationType::Sentences,
            }
        }

        #[method(autocorrectionType)]
        fn autocorrection_type(&self) -> UITextAutocorrectionType {
            match self.input_type() {
                Some(InputType::Email | InputType::Password) => UITextAutocorrectionType::No,
                _ => UITextAutocorrectionType::Default,
            }
        }

        #[method(returnKeyType)]
        fn return_key_type(&self) -> UIReturnKeyType {
            match self.input() {
                Some(input) if input.input_type == InputType::Multiline => {
                    UIReturnKeyType::UIReturnKeyDefault
                }
                Some(input) if input.can_submit => UIReturnKeyType::UIReturnKeyDone,
                _ => UIReturnKeyType::UIReturnKeyNext,
            }
        }
    }

    #[allow(non_snake_case)]
    unsafe impl UIKeyInput for TextInputView {
        #[method(hasText)]
        fn hasText(&self) -> bool {
            self.input()
                .is_some_and(|input| !input.text.is_empty())
        }

        // Like Flutter, work around iOS sending only the first half of a
        // character that was just deleted, such as an emoji, when it's typed
        // again (https://github.com/flutter/flutter/issues/111494).
        #[method(insertText:)]
        fn insertText(&self, text: &NSString) {
            let Some(input) = self.input() else {
                return;
            };
            let mut text = utf16_units(text);
            let deleted = self.ivars().deleted_character.take();
            if let (Some(deleted), [unit]) = (deleted, text.as_slice())
                && is_surrogate(*unit)
                && deleted.first() == Some(unit)
            {
                text = deleted;
            }
            let text = String::from_utf16_lossy(&text);
            if text == "\n" && input.input_type != InputType::Multiline {
                if input.can_submit {
                    self.edit(&[ImeEdit::Submit]);
                } else if let Some(content_view) = self.ivars().content_view.load() {
                    content_view.handle_key(KeyEvent {
                        key: Key::Tab,
                        state: KeyState::Pressed,
                        modifiers: Modifiers::default(),
                    });
                }
                return;
            }
            let range = input
                .composition
                .clone()
                .unwrap_or_else(|| byte_selection(&input));
            self.replace(range, text);
        }

        #[method(deleteBackward)]
        fn deleteBackward(&self) {
            let Some(input) = self.input() else {
                return;
            };
            match input.composition.clone() {
                Some(composition) => self.replace(composition, String::new()),
                None => {
                    let deleted = deleted_character(&input)
                        .filter(|text| text.iter().any(|unit| is_surrogate(*unit)));
                    *self.ivars().deleted_character.borrow_mut() = deleted;
                    self.press(Key::Backspace);
                }
            }
        }
    }

    #[allow(non_snake_case)]
    unsafe impl UITextInput for TextInputView {
        #[method_id(textInRange:)]
        fn textInRange(&self, range: Option<&UITextRange>) -> Option<Retained<NSString>> {
            range.and_then(|range| self.text_in_range(range))
        }

        #[method(replaceRange:withText:)]
        fn replaceRange_withText(&self, range: Option<&UITextRange>, text: &NSString) {
            let Some(range) = range.and_then(TextRange::range) else {
                return;
            };
            let Some(input) = self.input() else {
                return;
            };
            self.replace(byte_range(&input.text, range), string(text));
        }

        #[method_id(selectedTextRange)]
        fn selectedTextRange(&self) -> Option<Retained<UITextRange>> {
            self.input()
                .map(|input| self.range(utf16_selection(&input)))
        }

        #[method(setSelectedTextRange:)]
        fn setSelectedTextRange(&self, range: Option<&UITextRange>) {
            if let Some(range) = range.and_then(TextRange::range) {
                self.set_selection(range);
            }
        }

        #[method_id(markedTextRange)]
        fn markedTextRange(&self) -> Option<Retained<UITextRange>> {
            self.input()
                .and_then(|input| utf16_composition(&input))
                .map(|composition| self.range(composition))
        }

        #[method_id(markedTextStyle)]
        fn markedTextStyle(
            &self,
        ) -> Option<Retained<NSDictionary<NSAttributedStringKey, AnyObject>>> {
            None
        }

        #[method(setMarkedTextStyle:)]
        fn setMarkedTextStyle(
            &self,
            _style: Option<&NSDictionary<NSAttributedStringKey, AnyObject>>,
        ) {
        }

        #[method(setMarkedText:selectedRange:)]
        fn setMarkedText_selectedRange(
            &self,
            marked_text: Option<&NSString>,
            selected_range: NSRange,
        ) {
            let Some(input) = self.input() else {
                return;
            };
            let range = input
                .composition
                .clone()
                .unwrap_or_else(|| byte_selection(&input));
            let text = marked_text.map(string).unwrap_or_default();
            let start = range.start;
            let selection = byte_range(
                &text,
                selected_range.location..selected_range.location + selected_range.length,
            );
            let composition = (!text.is_empty()).then(|| start..start + text.len());
            self.edit(&[
                ImeEdit::Replace { range, text },
                ImeEdit::SetComposition(composition),
                ImeEdit::SetSelection {
                    anchor: start + selection.start,
                    focus: start + selection.end,
                },
            ]);
        }

        #[method(unmarkText)]
        fn unmarkText(&self) {
            self.edit(&[ImeEdit::SetComposition(None)]);
        }

        #[method_id(beginningOfDocument)]
        fn beginningOfDocument(&self) -> Retained<UITextPosition> {
            self.position(0)
        }

        #[method_id(endOfDocument)]
        fn endOfDocument(&self) -> Retained<UITextPosition> {
            self.position(self.utf16_len())
        }

        #[method_id(textRangeFromPosition:toPosition:)]
        fn textRangeFromPosition_toPosition(
            &self,
            from_position: Option<&UITextPosition>,
            to_position: Option<&UITextPosition>,
        ) -> Option<Retained<UITextRange>> {
            let from = from_position.and_then(TextPosition::index);
            let to = to_position.and_then(TextPosition::index);
            from.zip(to)
                .map(|(from, to)| self.range(from.min(to)..from.max(to)))
        }

        // UIKit's tokenizer finds characters by stepping over code units, even
        // in the middle of a character.
        #[method_id(positionFromPosition:offset:)]
        fn positionFromPosition_offset(
            &self,
            position: Option<&UITextPosition>,
            offset: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            let index = position.and_then(TextPosition::index);
            let index = index.and_then(|index| index.checked_add_signed(offset));
            index
                .filter(|index| *index <= self.utf16_len())
                .map(|index| self.position(index))
        }

        #[method_id(positionFromPosition:inDirection:offset:)]
        fn positionFromPosition_inDirection_offset(
            &self,
            position: Option<&UITextPosition>,
            direction: UITextLayoutDirection,
            offset: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            position.and_then(|position| match direction {
                UITextLayoutDirection::Up => self.vertical_position(position, -offset),
                UITextLayoutDirection::Down => self.vertical_position(position, offset),
                UITextLayoutDirection::Left => self.position_by_characters(position, -offset),
                _ => self.position_by_characters(position, offset),
            })
        }

        #[method(comparePosition:toPosition:)]
        fn comparePosition_toPosition(
            &self,
            position: Option<&UITextPosition>,
            other: Option<&UITextPosition>,
        ) -> NSComparisonResult {
            let (Some(position), Some(other)) = (
                position.and_then(TextPosition::index),
                other.and_then(TextPosition::index),
            ) else {
                return NSComparisonResult::Same;
            };
            position.cmp(&other).into()
        }

        #[method(offsetFromPosition:toPosition:)]
        fn offsetFromPosition_toPosition(
            &self,
            from: Option<&UITextPosition>,
            to_position: Option<&UITextPosition>,
        ) -> NSInteger {
            let (Some(from), Some(to)) = (
                from.and_then(TextPosition::index),
                to_position.and_then(TextPosition::index),
            ) else {
                return 0;
            };
            to as NSInteger - from as NSInteger
        }

        #[method_id(inputDelegate)]
        fn inputDelegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
            self.input_delegate()
        }

        #[method(setInputDelegate:)]
        fn setInputDelegate(&self, delegate: Option<&ProtocolObject<dyn UITextInputDelegate>>) {
            *self.ivars().input_delegate.borrow_mut() = delegate.map(retain_delegate);
        }

        #[method_id(tokenizer)]
        fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
            let tokenizer = self.ivars().tokenizer.get().expect("set by `new`").clone();
            ProtocolObject::from_retained(Retained::into_super(tokenizer))
        }

        #[method_id(positionWithinRange:farthestInDirection:)]
        fn positionWithinRange_farthestInDirection(
            &self,
            range: Option<&UITextRange>,
            direction: UITextLayoutDirection,
        ) -> Option<Retained<UITextPosition>> {
            range.and_then(TextRange::range).map(|range| {
                let index = match direction {
                    UITextLayoutDirection::Left | UITextLayoutDirection::Up => range.start,
                    _ => range.end,
                };
                self.position(index)
            })
        }

        #[method_id(characterRangeByExtendingPosition:inDirection:)]
        fn characterRangeByExtendingPosition_inDirection(
            &self,
            position: Option<&UITextPosition>,
            direction: UITextLayoutDirection,
        ) -> Option<Retained<UITextRange>> {
            let index = position.and_then(TextPosition::index);
            index.and_then(|index| self.character_range_by_extending(index, direction))
        }

        #[method(baseWritingDirectionForPosition:inDirection:)]
        fn baseWritingDirectionForPosition_inDirection(
            &self,
            _position: Option<&UITextPosition>,
            _direction: UITextStorageDirection,
        ) -> NSWritingDirection {
            NSWritingDirection::Natural
        }

        #[method(setBaseWritingDirection:forRange:)]
        fn setBaseWritingDirection_forRange(
            &self,
            _writing_direction: NSWritingDirection,
            _range: Option<&UITextRange>,
        ) {
        }

        #[method(firstRectForRange:)]
        fn firstRectForRange(&self, range: Option<&UITextRange>) -> CGRect {
            let range = range.and_then(TextRange::range);
            range
                .and_then(|range| self.rects(range).into_iter().next())
                .unwrap_or(CGRect::ZERO)
        }

        #[method(caretRectForPosition:)]
        fn caretRectForPosition(&self, position: Option<&UITextPosition>) -> CGRect {
            let index = position.and_then(TextPosition::index);
            index
                .and_then(|index| self.rects(index..index).into_iter().next())
                .unwrap_or(CGRect::ZERO)
        }

        #[method_id(selectionRectsForRange:)]
        fn selectionRectsForRange(
            &self,
            range: Option<&UITextRange>,
        ) -> Retained<NSArray<UITextSelectionRect>> {
            let rects = range.and_then(TextRange::range).map_or_else(Vec::new, |range| {
                self.rects(range)
            });
            TextSelectionRect::array(MainThreadMarker::from(self), &rects)
        }

        #[method_id(closestPositionToPoint:)]
        fn closestPositionToPoint(&self, point: CGPoint) -> Option<Retained<UITextPosition>> {
            self.closest_position(point, 0..self.utf16_len())
        }

        #[method_id(closestPositionToPoint:withinRange:)]
        fn closestPositionToPoint_withinRange(
            &self,
            point: CGPoint,
            range: Option<&UITextRange>,
        ) -> Option<Retained<UITextPosition>> {
            let range = range.and_then(TextRange::range);
            range.and_then(|range| self.closest_position(point, range))
        }

        #[method_id(characterRangeAtPoint:)]
        fn characterRangeAtPoint(&self, point: CGPoint) -> Option<Retained<UITextRange>> {
            self.character_range_at(point)
        }
    }
);

impl TextInputView {
    pub(crate) fn new(
        mtm: MainThreadMarker,
        content_view: &ContentView,
        adapter: &Adapter,
    ) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(TextInputViewIvars {
            content_view: WeakId::new(content_view),
            input_delegate: RefCell::new(None),
            tokenizer: OnceCell::new(),
            reported: RefCell::new(None),
            deleted_character: RefCell::new(None),
            accessibility_enabled: Cell::new(false),
        });
        // The input system ignores a view without a size.
        let frame = CGRect::new(CGPoint::ZERO, CGSize::new(1.0, 1.0));
        let this: Retained<Self> = unsafe { msg_send_id![super(this), initWithFrame: frame] };
        // SAFETY: This view conforms to `UITextInput`.
        let tokenizer = unsafe { adapter.text_tokenizer(Retained::as_ptr(&this) as *mut c_void) };
        let _ = this.ivars().tokenizer.set(tokenizer);
        this
    }

    fn input(&self) -> Option<TextInputInfo> {
        self.ivars().reported.borrow().clone()
    }

    fn focused_text_input(&self) -> Option<TextInputInfo> {
        let content_view = self.ivars().content_view.load()?;
        content_view.ivars().ui.borrow().focused_text_input()
    }

    fn input_type(&self) -> Option<InputType> {
        self.input().map(|input| input.input_type)
    }

    fn attributed_text(&self) -> Option<Retained<NSAttributedString>> {
        let input = self.input()?;
        let content_view = self.ivars().content_view.load()?;
        let adapter = content_view.ivars().adapter.borrow();
        let text = adapter.as_ref()?.edited_attributed_text()?;
        (text.string().to_string() == input.text).then_some(text)
    }

    fn utf16_len(&self) -> usize {
        self.input().map_or(0, |input| utf16(&input.text).len())
    }

    fn position(&self, index: usize) -> Retained<UITextPosition> {
        Retained::into_super(TextPosition::new(MainThreadMarker::from(self), index))
    }

    fn range(&self, range: Range<usize>) -> Retained<UITextRange> {
        Retained::into_super(TextRange::new(MainThreadMarker::from(self), range))
    }

    fn text_in_range(&self, range: &UITextRange) -> Option<Retained<NSString>> {
        let range = TextRange::range(range)?;
        let text = utf16(&self.input()?.text);
        let text = text.get(range)?;
        Some(NSString::from_str(&String::from_utf16_lossy(text)))
    }

    fn character_range_by_extending(
        &self,
        index: usize,
        direction: UITextLayoutDirection,
    ) -> Option<Retained<UITextRange>> {
        let lines = match direction {
            UITextLayoutDirection::Up => -1,
            UITextLayoutDirection::Down => 1,
            _ => 0,
        };
        if lines != 0 {
            let other = self.vertical_index(index, lines)?;
            return Some(self.range(index.min(other)..index.max(other)));
        }
        let text = NSString::from_str(&self.input()?.text);
        if index > text.length() {
            return None;
        }
        let range = match direction {
            UITextLayoutDirection::Left if index > 0 => {
                composed_character_range(&text, index - 1).start..index
            }
            UITextLayoutDirection::Left => index..index,
            _ if index < text.length() => index..composed_character_range(&text, index).end,
            _ => index..index,
        };
        Some(self.range(range))
    }

    fn position_by_characters(
        &self,
        position: &UITextPosition,
        offset: NSInteger,
    ) -> Option<Retained<UITextPosition>> {
        let text = NSString::from_str(&self.input()?.text);
        let mut index = TextPosition::index(position)?;
        if index > text.length() {
            return None;
        }
        for _ in 0..offset.unsigned_abs() {
            index = if offset > 0 {
                (index < text.length()).then(|| composed_character_range(&text, index).end)?
            } else {
                (index > 0).then(|| composed_character_range(&text, index - 1).start)?
            };
        }
        Some(self.position(index))
    }

    fn vertical_position(
        &self,
        position: &UITextPosition,
        lines: NSInteger,
    ) -> Option<Retained<UITextPosition>> {
        let index = TextPosition::index(position)?;
        Some(self.position(self.vertical_index(index, lines)?))
    }

    fn vertical_index(&self, index: usize, lines: NSInteger) -> Option<usize> {
        let (input, layout) = self.layout()?;
        if index > utf16(&input.text).len() {
            return None;
        }
        let offset = layout.vertical_offset(byte_offset(&input.text, index), lines);
        Some(utf16_offset(&input.text, offset))
    }

    fn layout(&self) -> Option<(TextInputInfo, TextLayout)> {
        let input = self.input()?;
        let content_view = self.ivars().content_view.load()?;
        let ui = content_view.ivars().ui.borrow();
        // The input system can ask about the text it was last told about,
        // before `sync` tells it about the UI's newer text.
        if ui.text_input(input.id)?.text != input.text {
            return None;
        }
        let layout = ui.text_layout(input.id)?;
        Some((input, layout))
    }

    fn rects(&self, range: Range<usize>) -> Vec<CGRect> {
        let Some((input, layout)) = self.layout() else {
            return Vec::new();
        };
        let range = byte_range(&input.text, range);
        let rects = if range.is_empty() {
            vec![layout.caret_bounds(range.start)]
        } else {
            layout.range_bounds(range)
        };
        rects
            .into_iter()
            .filter_map(|rect| self.view_rect(rect))
            .collect()
    }

    fn closest_position(
        &self,
        point: CGPoint,
        range: Range<usize>,
    ) -> Option<Retained<UITextPosition>> {
        let (input, layout) = self.layout()?;
        let range = byte_range(&input.text, range);
        let offset = layout.offset_at_point(self.layout_point(point)?, range);
        Some(self.position(utf16_offset(&input.text, offset)))
    }

    fn character_range_at(&self, point: CGPoint) -> Option<Retained<UITextRange>> {
        let (input, layout) = self.layout()?;
        let range = layout.character_at_point(self.layout_point(point)?)?;
        Some(self.range(utf16_range(&input.text, range)))
    }

    fn view_rect(&self, rect: Rect) -> Option<CGRect> {
        let content_view = self.ivars().content_view.load()?;
        let scale = content_view.contentScaleFactor();
        let rect = CGRect::new(
            CGPoint::new(rect.x0 / scale, rect.y0 / scale),
            CGSize::new(rect.width() / scale, rect.height() / scale),
        );
        Some(unsafe { self.convertRect_fromView(rect, Some(&content_view)) })
    }

    fn layout_point(&self, point: CGPoint) -> Option<Point> {
        let content_view = self.ivars().content_view.load()?;
        let scale = content_view.contentScaleFactor();
        let point = unsafe { self.convertPoint_toView(point, Some(&content_view)) };
        Some(Point::new(point.x * scale, point.y * scale))
    }

    fn input_delegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
        self.ivars()
            .input_delegate
            .borrow()
            .as_deref()
            .map(retain_delegate)
    }

    /// Tells the input system, as Apple does even when an assistive
    /// technology is the one selecting.
    fn set_selection(&self, range: Range<usize>) {
        let Some(input) = self.input() else {
            return;
        };
        let range = round_away_from_caret(&input, range);
        let range = byte_range(&input.text, range);
        let this: &ProtocolObject<dyn UITextInput> = ProtocolObject::from_ref(self);
        let delegate = self.input_delegate();
        if let Some(delegate) = &delegate {
            unsafe { delegate.selectionWillChange(Some(this)) };
        }
        self.edit(&[ImeEdit::SetSelection {
            anchor: range.start,
            focus: range.end,
        }]);
        if let Some(delegate) = &delegate {
            unsafe { delegate.selectionDidChange(Some(this)) };
        }
    }

    fn edit(&self, edits: &[ImeEdit]) {
        let (Some(content_view), Some(input)) = (self.ivars().content_view.load(), self.input())
        else {
            return;
        };
        content_view.edit_text(input.id, edits);
        let input = content_view.ivars().ui.borrow().text_input(input.id);
        *self.ivars().reported.borrow_mut() = input;
    }

    fn replace(&self, byte_range: Range<usize>, text: String) {
        let caret = byte_range.start + text.len();
        self.edit(&[
            ImeEdit::Replace {
                range: byte_range,
                text,
            },
            ImeEdit::SetComposition(None),
            ImeEdit::SetSelection {
                anchor: caret,
                focus: caret,
            },
        ]);
    }

    fn press(&self, key: Key) {
        let (Some(content_view), Some(input)) = (self.ivars().content_view.load(), self.input())
        else {
            return;
        };
        if self.focused_text_input().map(|focused| focused.id) != Some(input.id) {
            return;
        }
        content_view.handle_key(KeyEvent {
            key,
            state: KeyState::Pressed,
            modifiers: Modifiers::default(),
        });
        let input = content_view.ivars().ui.borrow().text_input(input.id);
        *self.ivars().reported.borrow_mut() = input;
    }

    pub(crate) fn sync(&self, show_keyboard: bool) {
        let input = self.focused_text_input();
        let is_first_responder = unsafe { self.isFirstResponder() };
        let Some(input) = input else {
            if is_first_responder {
                unsafe { self.resignFirstResponder() };
            }
            *self.ivars().reported.borrow_mut() = None;
            return;
        };
        if !is_first_responder {
            if show_keyboard {
                let id = input.id;
                *self.ivars().reported.borrow_mut() = Some(input);
                if unsafe { self.becomeFirstResponder() } {
                    self.move_caret_to_end();
                    self.disable_accessibility();
                    unsafe {
                        let _: () = msg_send![
                            self,
                            performSelector: sel!(enableAccessibility),
                            withObject: null_mut::<AnyObject>(),
                            afterDelay: ACCESSIBILITY_ENABLING_DELAY,
                        ];
                    }
                    self.set_edited_node(Some(id));
                }
            }
            return;
        }

        let Some(reported) = self.input() else {
            *self.ivars().reported.borrow_mut() = Some(input);
            return;
        };
        let is_other_input = reported.id != input.id;
        if is_other_input && reported.composition.is_some() {
            // The input system thinks the composition is over once it is
            // editing another text input.
            if let Some(content_view) = self.ivars().content_view.load() {
                content_view.edit_text(reported.id, &[ImeEdit::SetComposition(None)]);
            }
        }
        let is_same_input = reported.id == input.id
            && reported.input_type == input.input_type
            && reported.can_submit == input.can_submit;
        let text_changed = !is_same_input
            || reported.text != input.text
            || reported.composition != input.composition;
        let selection_changed = utf16_selection(&reported) != utf16_selection(&input);

        // The input system compares what the view says before and after, as
        // VoiceOver does to announce what was selected or unselected, so the
        // view must only say what changed in between.
        let this: &ProtocolObject<dyn UITextInput> = ProtocolObject::from_ref(self);
        let delegate = self.input_delegate();
        if let Some(delegate) = &delegate {
            unsafe {
                if text_changed {
                    delegate.textWillChange(Some(this));
                }
                if selection_changed {
                    delegate.selectionWillChange(Some(this));
                }
            }
        }
        let id = input.id;
        *self.ivars().reported.borrow_mut() = Some(input);
        if !is_same_input {
            self.set_edited_node(Some(id));
        }
        if let Some(delegate) = &delegate {
            unsafe {
                if selection_changed {
                    delegate.selectionDidChange(Some(this));
                }
                if text_changed {
                    delegate.textDidChange(Some(this));
                }
            }
        }
        if !is_same_input {
            // The keyboard only picks up new traits, like those of a password
            // being shown, when reloaded.
            unsafe { self.reloadInputViews() };
        }
        if is_other_input {
            self.move_caret_to_end();
        }
    }

    fn move_caret_to_end(&self) {
        let len = self.utf16_len();
        self.set_selection(len..len);
    }
}

impl TextInputView {
    fn disable_accessibility(&self) {
        self.ivars().accessibility_enabled.set(false);
        unsafe {
            let _: () = msg_send![
                NSObject::class(),
                cancelPreviousPerformRequestsWithTarget: self,
                selector: sel!(enableAccessibility),
                object: null_mut::<AnyObject>(),
            ];
        }
    }

    fn set_edited_node(&self, node_id: Option<NodeId>) {
        let Some(content_view) = self.ivars().content_view.load() else {
            return;
        };
        let adapter = content_view.ivars().adapter.borrow();
        let Some(adapter) = &*adapter else {
            return;
        };
        match node_id {
            // SAFETY: This view conforms to `UITextInput`.
            Some(node_id) => unsafe {
                adapter.set_text_input_view(
                    self as *const Self as *mut c_void,
                    node_id,
                    TreeId::ROOT,
                )
            },
            None => adapter.clear_text_input_view(),
        }
    }
}

fn retain_delegate(
    delegate: &ProtocolObject<dyn UITextInputDelegate>,
) -> Retained<ProtocolObject<dyn UITextInputDelegate>> {
    // SAFETY: The pointer comes from a valid reference, so it isn't null.
    unsafe { Retained::retain(delegate as *const _ as *mut _) }.unwrap()
}

fn word_at_caret(input: &TextInputInfo) -> Option<Range<usize>> {
    let caret = utf16_offset(&input.text, input.selection_focus);
    let mut words = Vec::new();
    let mut index = 0;
    let mut start = None;
    for c in input.text.chars() {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(index),
            (false, Some(word_start)) => {
                words.push(word_start..index);
                start = None;
            }
            _ => (),
        }
        index += c.len_utf16();
    }
    words.extend(start.map(|word_start| word_start..index));
    words
        .into_iter()
        .find(|word| word.start <= caret && caret <= word.end)
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// The UTF-16 code units of `text`, which, unlike `NSString::to_string`,
/// copes with half of a character.
fn utf16_units(text: &NSString) -> Vec<u16> {
    (0..text.length())
        .map(|index| unsafe { text.characterAtIndex(index) })
        .collect()
}

fn string(text: &NSString) -> String {
    String::from_utf16_lossy(&utf16_units(text))
}

fn is_surrogate(unit: u16) -> bool {
    (0xd800..=0xdfff).contains(&unit)
}

fn composed_character_range(text: &NSString, index: usize) -> Range<usize> {
    let range = unsafe { text.rangeOfComposedCharacterSequenceAtIndex(index) };
    range.location..range.location + range.length
}

/// Like Flutter, only the first character, since iOS only breaks the
/// insertion of a single one.
fn deleted_character(input: &TextInputInfo) -> Option<Vec<u16>> {
    let text = utf16(&input.text);
    let ns_text = NSString::from_str(&input.text);
    let selection = utf16_selection(input);
    let range = if selection.is_empty() {
        let caret = selection.start.checked_sub(1)?;
        composed_character_range(&ns_text, caret).start..selection.end
    } else {
        let character = composed_character_range(&ns_text, selection.start);
        character.start..character.end.min(selection.end)
    };
    text.get(range).map(<[u16]>::to_vec)
}

fn utf16_offset(text: &str, offset: usize) -> usize {
    text[..offset].encode_utf16().count()
}

/// Rounded down to a code point boundary.
fn byte_offset(text: &str, utf16_offset: usize) -> usize {
    let mut utf16_length = 0;
    text.char_indices()
        .find(|(_, c)| {
            utf16_length += c.len_utf16();
            utf16_length > utf16_offset
        })
        .map_or(text.len(), |(offset, _)| offset)
}

// VoiceOver moves through a password by code units, so rounding toward the
// caret would keep it from ever crossing an emoji.
fn round_away_from_caret(input: &TextInputInfo, range: Range<usize>) -> Range<usize> {
    let text = NSString::from_str(&input.text);
    let caret = utf16_selection(input).start;
    let round = |index: usize| {
        if index >= text.length() {
            return index;
        }
        let character = composed_character_range(&text, index);
        if index == character.start || index < caret {
            character.start
        } else {
            character.end
        }
    };
    round(range.start)..round(range.end)
}

fn byte_range(text: &str, range: Range<usize>) -> Range<usize> {
    byte_offset(text, range.start)..byte_offset(text, range.end)
}

fn utf16_range(text: &str, range: Range<usize>) -> Range<usize> {
    utf16_offset(text, range.start)..utf16_offset(text, range.end)
}

fn byte_selection(input: &TextInputInfo) -> Range<usize> {
    let (anchor, focus) = (input.selection_anchor, input.selection_focus);
    anchor.min(focus)..anchor.max(focus)
}

fn utf16_selection(input: &TextInputInfo) -> Range<usize> {
    utf16_range(&input.text, byte_selection(input))
}

fn utf16_composition(input: &TextInputInfo) -> Option<Range<usize>> {
    let composition = input.composition.clone()?;
    Some(utf16_range(&input.text, composition))
}
