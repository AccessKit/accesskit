// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from the Flutter engine.
// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

//! VoiceOver may hand positions and ranges from the application's view to an
//! [`InactiveTextInput`] and back, so both use [`TextPosition`] and
//! [`TextRange`].

use accesskit_consumer::{FullNodeId, NodeRef, TextPosition as Position};
use objc2::{
    ClassType, DeclaredClass, declare_class, msg_send_id,
    mutability::MainThreadOnly,
    rc::Retained,
    runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{
    CGPoint, CGRect, MainThreadMarker, NSArray, NSAttributedStringKey, NSComparisonResult,
    NSCopying, NSDictionary, NSInteger, NSRange, NSString, NSZone,
};
use objc2_ui_kit::{
    NSWritingDirection, UIKeyInput, UIResponder, UITextDirection, UITextGranularity, UITextInput,
    UITextInputDelegate, UITextInputStringTokenizer, UITextInputTokenizer, UITextInputTraits,
    UITextLayoutDirection, UITextPosition, UITextRange, UITextSelectionRect,
    UITextStorageDirection, UIView,
};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::{Rc, Weak},
};

use crate::{
    context::Context,
    util::{from_screen_point, to_cg_rect},
};

pub struct TextPositionIvars {
    index: usize,
}

declare_class!(
    /// A UTF-16 index, for the view passed to
    /// [`Adapter::set_text_input_view`](crate::Adapter::set_text_input_view).
    #[derive(Debug)]
    pub struct TextPosition;

    unsafe impl ClassType for TextPosition {
        #[inherits(NSObject)]
        type Super = UITextPosition;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitTextPosition";
    }

    impl DeclaredClass for TextPosition {
        type Ivars = TextPositionIvars;
    }

    unsafe impl NSObjectProtocol for TextPosition {}
);

impl TextPosition {
    pub fn new(mtm: MainThreadMarker, index: usize) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(TextPositionIvars { index });
        unsafe { msg_send_id![super(this), init] }
    }

    /// The UTF-16 index of `position`, or `None` if it isn't a
    /// [`TextPosition`].
    pub fn index(position: &UITextPosition) -> Option<usize> {
        // SAFETY: We just checked the class of the position.
        position
            .is_kind_of::<Self>()
            .then(|| unsafe { &*(position as *const UITextPosition as *const Self) })
            .map(|position| position.ivars().index)
    }
}

pub struct TextRangeIvars {
    range: Range<usize>,
}

declare_class!(
    /// A UTF-16 range, for the view passed to
    /// [`Adapter::set_text_input_view`](crate::Adapter::set_text_input_view).
    #[derive(Debug)]
    pub struct TextRange;

    unsafe impl ClassType for TextRange {
        #[inherits(NSObject)]
        type Super = UITextRange;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitTextRange";
    }

    impl DeclaredClass for TextRange {
        type Ivars = TextRangeIvars;
    }

    unsafe impl NSObjectProtocol for TextRange {}

    unsafe impl TextRange {
        #[method_id(start)]
        fn start(&self) -> Retained<UITextPosition> {
            let start = self.ivars().range.start;
            Retained::into_super(TextPosition::new(MainThreadMarker::from(self), start))
        }

        #[method_id(end)]
        fn end(&self) -> Retained<UITextPosition> {
            let end = self.ivars().range.end;
            Retained::into_super(TextPosition::new(MainThreadMarker::from(self), end))
        }

        #[method(isEmpty)]
        fn is_empty(&self) -> bool {
            self.ivars().range.is_empty()
        }
    }

    unsafe impl NSCopying for TextRange {
        #[method_id(copyWithZone:)]
        fn copy_with_zone(&self, _zone: *mut NSZone) -> Retained<Self> {
            Self::new(MainThreadMarker::from(self), self.ivars().range.clone())
        }
    }
);

impl TextRange {
    pub fn new(mtm: MainThreadMarker, range: Range<usize>) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(TextRangeIvars { range });
        unsafe { msg_send_id![super(this), init] }
    }

    /// The UTF-16 range of `range`, or `None` if it isn't a [`TextRange`].
    pub fn range(range: &UITextRange) -> Option<Range<usize>> {
        // SAFETY: We just checked the class of the range.
        range
            .is_kind_of::<Self>()
            .then(|| unsafe { &*(range as *const UITextRange as *const Self) })
            .map(|range| range.ivars().range.clone())
    }
}

pub struct TextSelectionRectIvars {
    rect: CGRect,
    contains_start: bool,
    contains_end: bool,
}

declare_class!(
    /// A horizontal, left-to-right selection rectangle, to return from
    /// `selectionRectsForRange:`.
    #[derive(Debug)]
    pub struct TextSelectionRect;

    unsafe impl ClassType for TextSelectionRect {
        #[inherits(NSObject)]
        type Super = UITextSelectionRect;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitTextSelectionRect";
    }

    impl DeclaredClass for TextSelectionRect {
        type Ivars = TextSelectionRectIvars;
    }

    unsafe impl NSObjectProtocol for TextSelectionRect {}

    unsafe impl TextSelectionRect {
        #[method(rect)]
        fn rect(&self) -> CGRect {
            self.ivars().rect
        }

        #[method(writingDirection)]
        fn writing_direction(&self) -> NSWritingDirection {
            NSWritingDirection::LeftToRight
        }

        #[method(containsStart)]
        fn contains_start(&self) -> bool {
            self.ivars().contains_start
        }

        #[method(containsEnd)]
        fn contains_end(&self) -> bool {
            self.ivars().contains_end
        }

        #[method(isVertical)]
        fn is_vertical(&self) -> bool {
            false
        }
    }
);

impl TextSelectionRect {
    pub fn new(
        mtm: MainThreadMarker,
        rect: CGRect,
        contains_start: bool,
        contains_end: bool,
    ) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(TextSelectionRectIvars {
            rect,
            contains_start,
            contains_end,
        });
        unsafe { msg_send_id![super(this), init] }
    }

    /// The rectangles of a selection, from its start to its end, as
    /// `selectionRectsForRange:` returns them.
    pub fn array(
        mtm: MainThreadMarker,
        rects: &[CGRect],
    ) -> Retained<NSArray<UITextSelectionRect>> {
        let last = rects.len().saturating_sub(1);
        let rects = rects
            .iter()
            .enumerate()
            .map(|(index, rect)| {
                Retained::into_super(Self::new(mtm, *rect, index == 0, index == last))
            })
            .collect();
        NSArray::from_vec(rects)
    }
}

pub(crate) type NodeLookup = Box<dyn Fn() -> Option<(Rc<Context>, FullNodeId)>>;

pub struct TextTokenizerIvars {
    node: NodeLookup,
}

declare_class!(
    /// A tokenizer for the view passed to
    /// [`Adapter::set_text_input_view`](crate::Adapter::set_text_input_view),
    /// made by [`Adapter::text_tokenizer`](crate::Adapter::text_tokenizer).
    #[derive(Debug)]
    pub struct TextTokenizer;

    unsafe impl ClassType for TextTokenizer {
        #[inherits(NSObject)]
        type Super = UITextInputStringTokenizer;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitTextTokenizer";
    }

    impl DeclaredClass for TextTokenizer {
        type Ivars = TextTokenizerIvars;
    }

    unsafe impl NSObjectProtocol for TextTokenizer {}

    unsafe impl TextTokenizer {
        #[method_id(rangeEnclosingPosition:withGranularity:inDirection:)]
        fn range_enclosing_position(
            &self,
            position: Option<&UITextPosition>,
            granularity: UITextGranularity,
            direction: UITextDirection,
        ) -> Option<Retained<UITextRange>> {
            position.and_then(|position| {
                if granularity == UITextGranularity::Line {
                    return self.line_enclosing_position(position, direction);
                }
                unsafe {
                    msg_send_id![
                        super(self),
                        rangeEnclosingPosition: position,
                        withGranularity: granularity,
                        inDirection: direction,
                    ]
                }
            })
        }
    }
);

impl TextTokenizer {
    pub(crate) fn new(text_input: &UIResponder, node: NodeLookup) -> Retained<Self> {
        let mtm = MainThreadMarker::from(text_input);
        let this = mtm.alloc::<Self>().set_ivars(TextTokenizerIvars { node });
        unsafe { msg_send_id![super(this), initWithTextInput: text_input] }
    }

    /// `UITextInputStringTokenizer` guesses where lines wrap, while the text
    /// runs say it.
    fn line_enclosing_position(
        &self,
        position: &UITextPosition,
        direction: UITextDirection,
    ) -> Option<Retained<UITextRange>> {
        let index = TextPosition::index(position)?;
        let (context, node_id) = (self.ivars().node)()?;
        let tree = context.tree.borrow();
        let state = tree.state();
        let node = state.node_by_id(node_id)?;
        let range = line_enclosing(&node, index, is_backward(direction))?;
        let range = TextRange::new(MainThreadMarker::from(self), range);
        Some(Retained::into_super(range))
    }
}

fn is_backward(direction: UITextDirection) -> bool {
    [
        UITextStorageDirection::Backward.0,
        UITextLayoutDirection::Left.0,
        UITextLayoutDirection::Up.0,
    ]
    .contains(&direction)
}

/// As Apple documents, a position between two lines belongs to the one in
/// `direction`.
fn line_enclosing(node: &NodeRef, index: usize, backward: bool) -> Option<Range<usize>> {
    if !node.supports_text_ranges() {
        return None;
    }
    let position = node.text_position_from_global_utf16_index(index)?;
    let character = if backward {
        if position.is_document_start() {
            return None;
        }
        position.backward_to_character_start()
    } else {
        if position.is_document_end() {
            return None;
        }
        position
    };
    Some(line_range(line_start(character)))
}

fn line_start(position: Position) -> Position {
    let position = position.biased_to_start();
    if position.is_line_start() {
        position
    } else {
        position.backward_to_line_start()
    }
}

/// The UTF-16 range of the line starting at `start`, without its line break.
fn line_range(start: Position) -> Range<usize> {
    let mut range = start.to_degenerate_range();
    range.set_end(start.forward_to_line_end());
    while !range.is_degenerate() && range.text().ends_with(['\n', '\r']) {
        range.set_end(range.end().backward_to_character_start());
    }
    range.start().to_global_utf16_index()..range.end().to_global_utf16_index()
}

pub(crate) fn composed_character_range(text: &NSString, index: usize) -> Range<usize> {
    let range = unsafe { text.rangeOfComposedCharacterSequenceAtIndex(index) };
    range.location..range.location + range.length
}

pub(crate) fn offset_by_characters(text: &NSString, index: usize, offset: isize) -> Option<usize> {
    let len = text.length();
    if index > len {
        return None;
    }
    let mut index = index;
    for _ in 0..offset.unsigned_abs() {
        index = if offset > 0 {
            (index < len).then(|| composed_character_range(text, index).end)?
        } else {
            (index > 0).then(|| composed_character_range(text, index - 1).start)?
        };
    }
    Some(index)
}

pub(crate) struct InactiveTextInputIvars {
    context: Weak<Context>,
    node_id: FullNodeId,
    text: RefCell<Retained<NSString>>,
    selection: RefCell<Option<Range<usize>>>,
    is_secure: Cell<bool>,
    tokenizer: RefCell<Option<Retained<TextTokenizer>>>,
}

declare_class!(
    /// A view, though never in a hierarchy, because UIKit only describes a
    /// view as a text input.
    #[derive(Debug)]
    pub(crate) struct InactiveTextInput;

    unsafe impl ClassType for InactiveTextInput {
        #[inherits(UIResponder, NSObject)]
        type Super = UIView;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitInactiveTextInput";
    }

    impl DeclaredClass for InactiveTextInput {
        type Ivars = InactiveTextInputIvars;
    }

    unsafe impl NSObjectProtocol for InactiveTextInput {}

    unsafe impl UITextInputTraits for InactiveTextInput {
        #[method(isSecureTextEntry)]
        fn is_secure_text_entry(&self) -> bool {
            self.ivars().is_secure.get()
        }
    }

    #[allow(non_snake_case)]
    unsafe impl UIKeyInput for InactiveTextInput {
        #[method(hasText)]
        fn hasText(&self) -> bool {
            self.len() > 0
        }

        #[method(insertText:)]
        fn insertText(&self, _text: &NSString) {}

        #[method(deleteBackward)]
        fn deleteBackward(&self) {}
    }

    #[allow(non_snake_case)]
    unsafe impl UITextInput for InactiveTextInput {
        #[method_id(textInRange:)]
        fn textInRange(&self, range: Option<&UITextRange>) -> Option<Retained<NSString>> {
            range.and_then(|range| self.text_in_range(range))
        }

        #[method(replaceRange:withText:)]
        fn replaceRange_withText(&self, _range: Option<&UITextRange>, _text: &NSString) {}

        #[method_id(selectedTextRange)]
        fn selectedTextRange(&self) -> Option<Retained<UITextRange>> {
            let selection = self.ivars().selection.borrow().clone();
            selection.map(|selection| self.range(selection))
        }

        #[method(setSelectedTextRange:)]
        fn setSelectedTextRange(&self, range: Option<&UITextRange>) {
            *self.ivars().selection.borrow_mut() = range.and_then(TextRange::range);
        }

        #[method_id(markedTextRange)]
        fn markedTextRange(&self) -> Option<Retained<UITextRange>> {
            None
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
            _marked_text: Option<&NSString>,
            _selected_range: NSRange,
        ) {
        }

        #[method(unmarkText)]
        fn unmarkText(&self) {}

        #[method_id(beginningOfDocument)]
        fn beginningOfDocument(&self) -> Retained<UITextPosition> {
            self.position(0)
        }

        #[method_id(endOfDocument)]
        fn endOfDocument(&self) -> Retained<UITextPosition> {
            self.position(self.len())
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
                .filter(|index| *index <= self.len())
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
                UITextLayoutDirection::Up => self.position_on_line(position, -offset),
                UITextLayoutDirection::Down => self.position_on_line(position, offset),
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
            let index = |position: Option<&UITextPosition>| position.and_then(TextPosition::index);
            match (index(position), index(other)) {
                (Some(position), Some(other)) => position.cmp(&other).into(),
                _ => NSComparisonResult::Same,
            }
        }

        #[method(offsetFromPosition:toPosition:)]
        fn offsetFromPosition_toPosition(
            &self,
            from: Option<&UITextPosition>,
            to_position: Option<&UITextPosition>,
        ) -> NSInteger {
            let index = |position: Option<&UITextPosition>| position.and_then(TextPosition::index);
            match (index(from), index(to_position)) {
                (Some(from), Some(to)) => to as NSInteger - from as NSInteger,
                _ => 0,
            }
        }

        // UIKit only assigns an input delegate to the text input it is
        // actually editing, which this never is.
        #[method_id(inputDelegate)]
        fn inputDelegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
            None
        }

        #[method(setInputDelegate:)]
        fn setInputDelegate(
            &self,
            _delegate: Option<&ProtocolObject<dyn UITextInputDelegate>>,
        ) {
        }

        #[method_id(tokenizer)]
        fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
            let tokenizer = self
                .ivars()
                .tokenizer
                .borrow_mut()
                .get_or_insert_with(|| {
                    let context = self.ivars().context.clone();
                    let node_id = self.ivars().node_id;
                    let node = move || Some((context.upgrade()?, node_id));
                    TextTokenizer::new(self, Box::new(node))
                })
                .clone();
            ProtocolObject::from_retained(Retained::into_super(tokenizer))
        }

        #[method_id(positionWithinRange:farthestInDirection:)]
        fn positionWithinRange_farthestInDirection(
            &self,
            range: Option<&UITextRange>,
            direction: UITextLayoutDirection,
        ) -> Option<Retained<UITextPosition>> {
            range.and_then(TextRange::range).map(|range| match direction {
                UITextLayoutDirection::Left | UITextLayoutDirection::Up => {
                    self.position(range.start)
                }
                _ => self.position(range.end),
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

        // The stand-in isn't in a window, so like the element's frame, these
        // are in screen coordinates.

        #[method(firstRectForRange:)]
        fn firstRectForRange(&self, range: Option<&UITextRange>) -> CGRect {
            let range = range.and_then(TextRange::range);
            let rects = range.map_or_else(Vec::new, |range| self.rects(range));
            rects.first().copied().unwrap_or(CGRect::ZERO)
        }

        #[method(caretRectForPosition:)]
        fn caretRectForPosition(&self, position: Option<&UITextPosition>) -> CGRect {
            let index = position.and_then(TextPosition::index);
            let rects = index.map_or_else(Vec::new, |index| self.rects(index..index));
            rects.first().copied().unwrap_or(CGRect::ZERO)
        }

        #[method_id(selectionRectsForRange:)]
        fn selectionRectsForRange(
            &self,
            range: Option<&UITextRange>,
        ) -> Retained<NSArray<UITextSelectionRect>> {
            let range = range.and_then(TextRange::range);
            let rects = range.map_or_else(Vec::new, |range| self.rects(range));
            TextSelectionRect::array(MainThreadMarker::from(self), &rects)
        }

        #[method_id(closestPositionToPoint:)]
        fn closestPositionToPoint(&self, point: CGPoint) -> Option<Retained<UITextPosition>> {
            self.index_at_point(point).map(|index| self.position(index))
        }

        #[method_id(closestPositionToPoint:withinRange:)]
        fn closestPositionToPoint_withinRange(
            &self,
            point: CGPoint,
            range: Option<&UITextRange>,
        ) -> Option<Retained<UITextPosition>> {
            let range = range.and_then(TextRange::range);
            let index = range.zip(self.index_at_point(point));
            index.map(|(range, index)| self.position(index.clamp(range.start, range.end)))
        }

        #[method_id(characterRangeAtPoint:)]
        fn characterRangeAtPoint(&self, point: CGPoint) -> Option<Retained<UITextRange>> {
            self.character_range_at_point(point)
                .map(|range| self.range(range))
        }
    }
);

impl InactiveTextInput {
    pub(crate) fn new(context: &Rc<Context>, node_id: FullNodeId) -> Retained<Self> {
        let this = context
            .mtm
            .alloc::<Self>()
            .set_ivars(InactiveTextInputIvars {
                context: Rc::downgrade(context),
                node_id,
                text: RefCell::new(NSString::new()),
                selection: RefCell::new(None),
                is_secure: Cell::new(false),
                tokenizer: RefCell::new(None),
            });
        unsafe { msg_send_id![super(this), init] }
    }

    pub(crate) fn set_contents(
        &self,
        text: &str,
        utf16_selection: Option<Range<usize>>,
        is_secure: bool,
    ) {
        *self.ivars().text.borrow_mut() = NSString::from_str(text);
        *self.ivars().selection.borrow_mut() = utf16_selection;
        self.ivars().is_secure.set(is_secure);
    }

    fn len(&self) -> usize {
        self.ivars().text.borrow().length()
    }

    fn resolve<T>(&self, f: impl FnOnce(&NodeRef, &UIView) -> Option<T>) -> Option<T> {
        let context = self.ivars().context.upgrade()?;
        let view = context.view.load()?;
        let tree = context.tree.borrow();
        let state = tree.state();
        let node = state.node_by_id(self.ivars().node_id)?;
        if !node.supports_text_ranges() {
            return None;
        }
        f(&node, &view)
    }

    fn rects(&self, range: Range<usize>) -> Vec<CGRect> {
        self.resolve(|node, view| {
            let start = node.text_position_from_global_utf16_index(range.start)?;
            let end = node.text_position_from_global_utf16_index(range.end)?;
            let mut text_range = start.to_degenerate_range();
            text_range.set_end(end);
            let mut lines = Vec::<accesskit::Rect>::new();
            for rect in text_range.bounding_boxes() {
                match lines.last_mut() {
                    Some(line) if rect.y0 < line.y1 && line.y0 < rect.y1 => {
                        *line = line.union(rect);
                    }
                    _ => lines.push(rect),
                }
            }
            Some(
                lines
                    .into_iter()
                    .map(|rect| to_cg_rect(view, rect))
                    .collect(),
            )
        })
        .unwrap_or_default()
    }

    fn index_at_point(&self, point: CGPoint) -> Option<usize> {
        self.resolve(|node, view| {
            let point = from_screen_point(view, node, point)?;
            Some(node.text_position_at_point(point).to_global_utf16_index())
        })
    }

    fn character_range_at_point(&self, point: CGPoint) -> Option<Range<usize>> {
        self.resolve(|node, view| {
            let position = node.text_position_at_point(from_screen_point(view, node, point)?);
            if position.is_document_end() {
                return None;
            }
            let start = position.to_global_utf16_index();
            Some(start..position.forward_to_character_end().to_global_utf16_index())
        })
    }

    fn position(&self, index: usize) -> Retained<UITextPosition> {
        Retained::into_super(TextPosition::new(MainThreadMarker::from(self), index))
    }

    fn range(&self, range: Range<usize>) -> Retained<UITextRange> {
        Retained::into_super(TextRange::new(MainThreadMarker::from(self), range))
    }

    fn text_in_range(&self, range: &UITextRange) -> Option<Retained<NSString>> {
        let range = TextRange::range(range)?;
        let text = self.ivars().text.borrow();
        (range.start <= range.end && range.end <= text.length()).then(|| unsafe {
            text.substringWithRange(NSRange::new(range.start, range.end - range.start))
        })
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
            let other = self.index_on_line(index, lines)?;
            return Some(self.range(index.min(other)..index.max(other)));
        }
        let text = self.ivars().text.borrow();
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

    fn position_on_line(
        &self,
        position: &UITextPosition,
        lines: NSInteger,
    ) -> Option<Retained<UITextPosition>> {
        let index = TextPosition::index(position)?;
        Some(self.position(self.index_on_line(index, lines)?))
    }

    fn index_on_line(&self, index: usize, lines: NSInteger) -> Option<usize> {
        self.resolve(|node, view| {
            let position = node
                .text_position_from_global_utf16_index(index)?
                .biased_to_start();
            let mut line = line_start(position);
            for _ in 0..lines.unsigned_abs() {
                if lines < 0 {
                    if line.is_document_start() {
                        return Some(0);
                    }
                    line = line.backward_to_line_start();
                } else {
                    let end = line.forward_to_line_end();
                    if end.is_document_end() {
                        return Some(end.to_global_utf16_index());
                    }
                    line = line.forward_to_line_start();
                }
            }
            let target = line_range(line);
            let caret = to_cg_rect(
                view,
                *position.to_degenerate_range().bounding_boxes().first()?,
            );
            let line_box = *line.to_degenerate_range().bounding_boxes().first()?;
            let line_box = to_cg_rect(view, line_box);
            let y = line_box.origin.y + line_box.size.height / 2.0;
            let point = from_screen_point(view, node, CGPoint::new(caret.origin.x, y))?;
            let index = node.text_position_at_point(point).to_global_utf16_index();
            Some(index.clamp(target.start, target.end))
        })
    }

    fn position_by_characters(
        &self,
        position: &UITextPosition,
        offset: NSInteger,
    ) -> Option<Retained<UITextPosition>> {
        let index = TextPosition::index(position)?;
        let index = offset_by_characters(&self.ivars().text.borrow(), index, offset)?;
        Some(self.position(index))
    }
}
