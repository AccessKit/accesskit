// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from the Flutter engine.
// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

//! UIKit only treats an element as a text input if it conforms to
//! `UITextInput`. [`TextInputNode`] forwards that protocol to the
//! application's view while the node is being edited, and to an
//! [`InactiveTextInput`] otherwise.

use accesskit::{Action, Role};
use accesskit_consumer::{FullNodeId, NodeRef};
use objc2::{
    ClassType, DeclaredClass, declare_class, msg_send, msg_send_id,
    mutability::MainThreadOnly,
    rc::Retained,
    runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel},
    sel,
};
use objc2_foundation::{
    CGPoint, CGRect, NSArray, NSAttributedStringKey, NSComparisonResult, NSDictionary, NSInteger,
    NSRange, NSString,
};
use objc2_ui_kit::{
    NSWritingDirection, UIAccessibilityElement, UIAccessibilityTraits, UIKeyInput, UIResponder,
    UITextInput, UITextInputDelegate, UITextInputTokenizer, UITextInputTraits,
    UITextLayoutDirection, UITextPosition, UITextRange, UITextSelectionRect,
    UITextStorageDirection, UIView,
};
use std::{ops::Range, rc::Rc};

use crate::{context::Context, filters::filter, node::PlatformNode, text::InactiveTextInput};

/// A private trait that native text fields don't have. Left unmasked, it makes
/// VoiceOver say "empty line" when the input is tapped and put the caret at
/// the start when editing starts.
const EMPTY_LINE_TRAIT: UIAccessibilityTraits = 0x800000000000;

pub(crate) struct TextInputNodeIvars {
    inactive: Retained<InactiveTextInput>,
}

declare_class!(
    #[derive(Debug)]
    pub(crate) struct TextInputNode;

    unsafe impl ClassType for TextInputNode {
        #[inherits(UIAccessibilityElement, UIResponder, NSObject)]
        type Super = PlatformNode;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitTextInputNode";
    }

    impl DeclaredClass for TextInputNode {
        type Ivars = TextInputNodeIvars;
    }

    unsafe impl NSObjectProtocol for TextInputNode {}

    unsafe impl TextInputNode {
        #[method_id(accessibilityLabel)]
        fn label(&self) -> Option<Retained<NSString>> {
            let label: Option<Retained<NSString>> =
                unsafe { msg_send_id![super(self), accessibilityLabel] };
            label.or_else(|| unsafe { msg_send_id![&*self.surrogate(), accessibilityLabel] })
        }

        #[method_id(accessibilityHint)]
        fn hint(&self) -> Option<Retained<NSString>> {
            let hint: Option<Retained<NSString>> =
                unsafe { msg_send_id![super(self), accessibilityHint] };
            hint.or_else(|| unsafe { msg_send_id![&*self.surrogate(), accessibilityHint] })
        }

        #[method_id(accessibilityValue)]
        fn value(&self) -> Option<Retained<NSString>> {
            let value: Option<Retained<NSString>> =
                unsafe { msg_send_id![super(self), accessibilityValue] };
            value.or_else(|| unsafe { msg_send_id![&*self.surrogate(), accessibilityValue] })
        }

        #[method(accessibilityTraits)]
        fn traits(&self) -> UIAccessibilityTraits {
            let traits: UIAccessibilityTraits =
                unsafe { msg_send![super(self), accessibilityTraits] };
            let surrogate_traits: UIAccessibilityTraits =
                unsafe { msg_send![&*self.surrogate(), accessibilityTraits] };
            (traits | surrogate_traits) & !EMPTY_LINE_TRAIT
        }

        // An inactive stand-in doesn't handle activation, so click to let the
        // application start editing.
        #[method(accessibilityActivate)]
        fn activate(&self) -> bool {
            let handled: Bool = unsafe { msg_send![&*self.surrogate(), accessibilityActivate] };
            handled.as_bool() || unsafe { msg_send![super(self), accessibilityActivate] }
        }

        // Recorded first, or the application's view would redirect
        // VoiceOver here again.
        #[method(accessibilityElementDidBecomeFocused)]
        fn element_did_become_focused(&self) {
            unsafe {
                let _: () = msg_send![super(self), accessibilityElementDidBecomeFocused];
                let _: () = msg_send![&*self.surrogate(), accessibilityElementDidBecomeFocused];
            }
        }

        #[method(accessibilityElementDidLoseFocus)]
        fn element_did_lose_focus(&self) {
            unsafe {
                let _: () = msg_send![&*self.surrogate(), accessibilityElementDidLoseFocus];
                let _: () = msg_send![super(self), accessibilityElementDidLoseFocus];
            }
        }

        #[method(cut:)]
        fn cut(&self, sender: Option<&AnyObject>) {
            self.forward_edit_action(sel!(cut:), sender);
        }

        #[method(copy:)]
        fn copy(&self, sender: Option<&AnyObject>) {
            self.forward_edit_action(sel!(copy:), sender);
        }

        #[method(paste:)]
        fn paste(&self, sender: Option<&AnyObject>) {
            self.forward_edit_action(sel!(paste:), sender);
        }

        #[method(selectAll:)]
        fn select_all(&self, sender: Option<&AnyObject>) {
            self.forward_edit_action(sel!(selectAll:), sender);
        }

        #[method(delete:)]
        fn delete(&self, sender: Option<&AnyObject>) {
            self.forward_edit_action(sel!(delete:), sender);
        }

        #[method(canPerformAction:withSender:)]
        fn can_perform_action(&self, action: Sel, sender: Option<&AnyObject>) -> bool {
            unsafe { self.surrogate().canPerformAction_withSender(action, sender) }
        }
    }

    // The application's view may not say that a password input is secure,
    // so the node's role counts too.
    unsafe impl UITextInputTraits for TextInputNode {
        #[method(isSecureTextEntry)]
        fn is_secure_text_entry(&self) -> bool {
            self.resolve(|node| node.is_password_input()).unwrap_or(false) || {
                let surrogate = self.surrogate();
                surrogate.respondsToSelector(sel!(isSecureTextEntry))
                    && unsafe { msg_send![&*surrogate, isSecureTextEntry] }
            }
        }
    }

    #[allow(non_snake_case)]
    unsafe impl UIKeyInput for TextInputNode {
        #[method(hasText)]
        fn hasText(&self) -> bool {
            unsafe { self.text_input().hasText() }
        }

        #[method(insertText:)]
        fn insertText(&self, text: &NSString) {
            unsafe { self.text_input().insertText(text) }
        }

        #[method(deleteBackward)]
        fn deleteBackward(&self) {
            unsafe { self.text_input().deleteBackward() }
        }
    }

    #[allow(non_snake_case)]
    unsafe impl UITextInput for TextInputNode {
        #[method_id(textInRange:)]
        fn textInRange(&self, range: Option<&UITextRange>) -> Option<Retained<NSString>> {
            range.and_then(|range| unsafe { self.text_input().textInRange(range) })
        }

        #[method(replaceRange:withText:)]
        fn replaceRange_withText(&self, range: Option<&UITextRange>, text: &NSString) {
            if let Some(range) = range {
                unsafe { self.text_input().replaceRange_withText(range, text) }
            }
        }

        #[method(shouldChangeTextInRange:replacementText:)]
        fn shouldChangeTextInRange_replacementText(
            &self,
            range: Option<&UITextRange>,
            text: &NSString,
        ) -> bool {
            let surrogate = self.surrogate();
            let selector = sel!(shouldChangeTextInRange:replacementText:);
            !surrogate.respondsToSelector(selector)
                || unsafe {
                    msg_send![&*surrogate, shouldChangeTextInRange: range, replacementText: text]
                }
        }

        #[method_id(selectedTextRange)]
        fn selectedTextRange(&self) -> Option<Retained<UITextRange>> {
            unsafe { self.text_input().selectedTextRange() }
        }

        #[method(setSelectedTextRange:)]
        fn setSelectedTextRange(&self, range: Option<&UITextRange>) {
            unsafe { self.text_input().setSelectedTextRange(range) }
        }

        #[method_id(markedTextRange)]
        fn markedTextRange(&self) -> Option<Retained<UITextRange>> {
            unsafe { self.text_input().markedTextRange() }
        }

        #[method_id(markedTextStyle)]
        fn markedTextStyle(
            &self,
        ) -> Option<Retained<NSDictionary<NSAttributedStringKey, AnyObject>>> {
            unsafe { self.text_input().markedTextStyle() }
        }

        #[method(setMarkedTextStyle:)]
        fn setMarkedTextStyle(
            &self,
            style: Option<&NSDictionary<NSAttributedStringKey, AnyObject>>,
        ) {
            unsafe { self.text_input().setMarkedTextStyle(style) }
        }

        #[method(setMarkedText:selectedRange:)]
        fn setMarkedText_selectedRange(
            &self,
            marked_text: Option<&NSString>,
            selected_range: NSRange,
        ) {
            unsafe {
                self.text_input()
                    .setMarkedText_selectedRange(marked_text, selected_range)
            }
        }

        #[method(unmarkText)]
        fn unmarkText(&self) {
            unsafe { self.text_input().unmarkText() }
        }

        #[method_id(beginningOfDocument)]
        fn beginningOfDocument(&self) -> Retained<UITextPosition> {
            unsafe { self.text_input().beginningOfDocument() }
        }

        #[method_id(endOfDocument)]
        fn endOfDocument(&self) -> Retained<UITextPosition> {
            unsafe { self.text_input().endOfDocument() }
        }

        #[method_id(textRangeFromPosition:toPosition:)]
        fn textRangeFromPosition_toPosition(
            &self,
            from_position: Option<&UITextPosition>,
            to_position: Option<&UITextPosition>,
        ) -> Option<Retained<UITextRange>> {
            let positions = from_position.zip(to_position);
            positions.and_then(|(from_position, to_position)| unsafe {
                self.text_input()
                    .textRangeFromPosition_toPosition(from_position, to_position)
            })
        }

        #[method_id(positionFromPosition:offset:)]
        fn positionFromPosition_offset(
            &self,
            position: Option<&UITextPosition>,
            offset: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            position.and_then(|position| unsafe {
                self.text_input().positionFromPosition_offset(position, offset)
            })
        }

        #[method_id(positionFromPosition:inDirection:offset:)]
        fn positionFromPosition_inDirection_offset(
            &self,
            position: Option<&UITextPosition>,
            direction: UITextLayoutDirection,
            offset: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            position.and_then(|position| unsafe {
                self.text_input()
                    .positionFromPosition_inDirection_offset(position, direction, offset)
            })
        }

        #[method(comparePosition:toPosition:)]
        fn comparePosition_toPosition(
            &self,
            position: Option<&UITextPosition>,
            other: Option<&UITextPosition>,
        ) -> NSComparisonResult {
            let (Some(position), Some(other)) = (position, other) else {
                return NSComparisonResult::Same;
            };
            unsafe { self.text_input().comparePosition_toPosition(position, other) }
        }

        #[method(offsetFromPosition:toPosition:)]
        fn offsetFromPosition_toPosition(
            &self,
            from: Option<&UITextPosition>,
            to_position: Option<&UITextPosition>,
        ) -> NSInteger {
            let (Some(from), Some(to_position)) = (from, to_position) else {
                return 0;
            };
            unsafe { self.text_input().offsetFromPosition_toPosition(from, to_position) }
        }

        #[method_id(inputDelegate)]
        fn inputDelegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
            unsafe { self.text_input().inputDelegate() }
        }

        #[method(setInputDelegate:)]
        fn setInputDelegate(&self, delegate: Option<&ProtocolObject<dyn UITextInputDelegate>>) {
            unsafe { self.text_input().setInputDelegate(delegate) }
        }

        #[method_id(tokenizer)]
        fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
            unsafe { self.text_input().tokenizer() }
        }

        #[method_id(positionWithinRange:farthestInDirection:)]
        fn positionWithinRange_farthestInDirection(
            &self,
            range: Option<&UITextRange>,
            direction: UITextLayoutDirection,
        ) -> Option<Retained<UITextPosition>> {
            range.and_then(|range| unsafe {
                self.text_input()
                    .positionWithinRange_farthestInDirection(range, direction)
            })
        }

        #[method_id(characterRangeByExtendingPosition:inDirection:)]
        fn characterRangeByExtendingPosition_inDirection(
            &self,
            position: Option<&UITextPosition>,
            direction: UITextLayoutDirection,
        ) -> Option<Retained<UITextRange>> {
            position.and_then(|position| unsafe {
                self.text_input()
                    .characterRangeByExtendingPosition_inDirection(position, direction)
            })
        }

        #[method(baseWritingDirectionForPosition:inDirection:)]
        fn baseWritingDirectionForPosition_inDirection(
            &self,
            position: Option<&UITextPosition>,
            direction: UITextStorageDirection,
        ) -> NSWritingDirection {
            let Some(position) = position else {
                return NSWritingDirection::Natural;
            };
            unsafe {
                self.text_input()
                    .baseWritingDirectionForPosition_inDirection(position, direction)
            }
        }

        #[method(setBaseWritingDirection:forRange:)]
        fn setBaseWritingDirection_forRange(
            &self,
            writing_direction: NSWritingDirection,
            range: Option<&UITextRange>,
        ) {
            let Some(range) = range else {
                return;
            };
            unsafe {
                self.text_input()
                    .setBaseWritingDirection_forRange(writing_direction, range)
            }
        }

        #[method(firstRectForRange:)]
        fn firstRectForRange(&self, range: Option<&UITextRange>) -> CGRect {
            range.map_or(CGRect::ZERO, |range| unsafe {
                self.text_input().firstRectForRange(range)
            })
        }

        #[method(caretRectForPosition:)]
        fn caretRectForPosition(&self, position: Option<&UITextPosition>) -> CGRect {
            position.map_or(CGRect::ZERO, |position| unsafe {
                self.text_input().caretRectForPosition(position)
            })
        }

        #[method_id(selectionRectsForRange:)]
        fn selectionRectsForRange(
            &self,
            range: Option<&UITextRange>,
        ) -> Retained<NSArray<UITextSelectionRect>> {
            range.map_or_else(NSArray::new, |range| unsafe {
                self.text_input().selectionRectsForRange(range)
            })
        }

        #[method_id(closestPositionToPoint:)]
        fn closestPositionToPoint(&self, point: CGPoint) -> Option<Retained<UITextPosition>> {
            unsafe { self.text_input().closestPositionToPoint(point) }
        }

        #[method_id(closestPositionToPoint:withinRange:)]
        fn closestPositionToPoint_withinRange(
            &self,
            point: CGPoint,
            range: Option<&UITextRange>,
        ) -> Option<Retained<UITextPosition>> {
            range.and_then(|range| unsafe {
                self.text_input()
                    .closestPositionToPoint_withinRange(point, range)
            })
        }

        #[method_id(characterRangeAtPoint:)]
        fn characterRangeAtPoint(&self, point: CGPoint) -> Option<Retained<UITextRange>> {
            unsafe { self.text_input().characterRangeAtPoint(point) }
        }

        #[method_id(textInputView)]
        fn textInputView(&self) -> Retained<UIView> {
            self.surrogate()
        }
    }
);

impl TextInputNode {
    /// Like Flutter, which only does this for text fields, a spin button
    /// only gets a [`TextInputNode`] if it has text to edit; otherwise it's
    /// adjustable.
    pub(crate) fn is_needed_for(node: &NodeRef) -> bool {
        node.is_text_input()
            && !node.is_read_only()
            && (node.role() != Role::SpinButton
                || node.supports_text_ranges()
                || node.supports_action(Action::ReplaceSelectedText, &filter))
    }

    pub(crate) fn new(context: &Rc<Context>, node_id: FullNodeId) -> Option<Retained<Self>> {
        let (ivars, container) = PlatformNode::init_args(context, node_id)?;
        let this = context.mtm.alloc::<Self>().set_ivars(TextInputNodeIvars {
            inactive: InactiveTextInput::new(context, node_id),
        });
        unsafe { msg_send_id![super(this), initWithAccessKitIvars: ivars, container: &*container] }
    }

    /// The inactive stand-in is brought up to date first.
    fn surrogate(&self) -> Retained<UIView> {
        let active_view = self
            .resolve_with_context(|node, _, context| {
                let active = context.active_text_input.borrow();
                let active = active
                    .as_ref()
                    .filter(|active| node.locate() == (active.node_id, active.tree_id))?;
                active.view.load()
            })
            .flatten();
        if let Some(view) = active_view {
            return view;
        }

        let inactive = &self.ivars().inactive;
        self.resolve(|node| {
            let (text, selection) = contents(node);
            inactive.set_contents(&text, selection, node.is_password_input());
        });
        Retained::into_super(inactive.clone())
    }

    fn text_input(&self) -> Retained<ProtocolObject<dyn UITextInput>> {
        // SAFETY: `InactiveTextInput` conforms to `UITextInput`, and the
        // caller of `Adapter::set_text_input_view` promised that the view it
        // passed does too.
        unsafe { Retained::cast(self.surrogate()) }
    }

    fn forward_edit_action(&self, action: Sel, sender: Option<&AnyObject>) {
        let surrogate = self.surrogate();
        if surrogate.respondsToSelector(action) {
            unsafe {
                let _: *mut AnyObject =
                    msg_send![&*surrogate, performSelector: action, withObject: sender];
            }
        }
    }
}

fn contents(node: &NodeRef) -> (String, Option<Range<usize>>) {
    if !node.supports_text_ranges() {
        return (node.value().unwrap_or_default(), None);
    }
    let selection = node
        .text_selection()
        .map(|range| range.start().to_global_utf16_index()..range.end().to_global_utf16_index());
    (node.document_range().text(), selection)
}

#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::{Node, NodeId, TreeId, TreeInfo, TreeUpdate};

    fn is_needed_for(node: Node) -> bool {
        let tree = accesskit_consumer::Tree::new(
            TreeUpdate {
                nodes: vec![(NodeId(0), node)],
                tree: Some(TreeInfo::new(NodeId(0))),
                tree_id: TreeId::ROOT,
                focus: NodeId(0),
            },
            false,
        );
        let state = tree.state();
        TextInputNode::is_needed_for(
            &state
                .node_by_tree_local_id(NodeId(0), TreeId::ROOT)
                .unwrap(),
        )
    }

    #[test]
    fn spin_buttons_need_text_to_be_text_inputs() {
        let mut node = Node::new(Role::SpinButton);
        node.set_numeric_value(42.0);
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
        assert!(!is_needed_for(node.clone()));
        node.add_action(Action::ReplaceSelectedText);
        assert!(is_needed_for(node));
    }

    #[test]
    fn text_inputs_need_to_be_editable() {
        assert!(is_needed_for(Node::new(Role::TextInput)));
        let mut node = Node::new(Role::TextInput);
        node.set_read_only();
        assert!(!is_needed_for(node));
    }
}
