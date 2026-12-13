// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from the Flutter engine.
// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

use accesskit::{Action, ActionRequest, Live, Rect, Role, Toggled};
use accesskit_consumer::{FilterResult, FullNodeId, NodeRef, Tree};
use objc2::{
    ClassType, DeclaredClass, declare_class, msg_send_id,
    mutability::MainThreadOnly,
    rc::{Allocated, Retained},
    runtime::{AnyObject, Bool},
};
use objc2_foundation::{CGRect, NSArray, NSAttributedString, NSObject, NSObjectProtocol, NSString};
use objc2_ui_kit::{
    UIAccessibilityContainerType, UIAccessibilityElement, UIAccessibilityScrollDirection,
    UIAccessibilityTraitAdjustable, UIAccessibilityTraitAllowsDirectInteraction,
    UIAccessibilityTraitButton, UIAccessibilityTraitHeader, UIAccessibilityTraitImage,
    UIAccessibilityTraitLink, UIAccessibilityTraitNone, UIAccessibilityTraitNotEnabled,
    UIAccessibilityTraitSearchField, UIAccessibilityTraitSelected, UIAccessibilityTraitStaticText,
    UIAccessibilityTraitUpdatesFrequently, UIAccessibilityTraits, UIResponder,
};
use std::{
    ffi::c_void,
    rc::{Rc, Weak},
};

use crate::{
    attributed_text::attributed_value,
    context::Context,
    filters::{filter, filter_for_is_accessibility_element},
    util::{UIAccessibilityExpandedStatus, to_cg_rect, to_screen_rect, toggle_button_trait},
};

#[derive(Debug, PartialEq)]
enum Value {
    Number(f64),
    String(String),
    Toggled(Toggled),
}

impl From<Value> for String {
    fn from(value: Value) -> Self {
        match value {
            Value::Toggled(Toggled::False) => "0".into(),
            Value::Toggled(Toggled::True) => "1".into(),
            Value::Toggled(Toggled::Mixed) => "2".into(),
            Value::Number(n) => n.to_string(),
            Value::String(s) => s,
        }
    }
}

#[derive(Debug, PartialEq)]
enum FrameSource {
    ViewBounds,
    Rect(Rect),
    Zero,
}

// Focus comes first so the other actions can be checked on their own.
const NON_SCROLL_ACTIONS: [Action; 10] = [
    Action::Focus,
    Action::Click,
    Action::Increment,
    Action::Decrement,
    Action::Expand,
    Action::Collapse,
    Action::CustomAction,
    Action::ReplaceSelectedText,
    Action::SetTextSelection,
    Action::SetValue,
];

pub(crate) struct NodeWrapper<'a>(pub(crate) &'a NodeRef<'a>);

impl NodeWrapper<'_> {
    pub(crate) fn label(&self) -> Option<String> {
        if self.0.label_comes_from_value() {
            self.0.value()
        } else {
            self.0.label()
        }
    }

    fn hint(&self) -> Option<String> {
        self.0.description()
    }

    fn value(&self) -> Option<Value> {
        if let Some(toggled) = self.0.toggled() {
            return Some(Value::Toggled(toggled));
        }
        if self.0.label_comes_from_value() {
            return None;
        }
        if let Some(value) = self.0.value() {
            return Some(Value::String(value));
        }
        if let Some(value) = self.0.numeric_value() {
            return Some(Value::Number(value));
        }
        None
    }

    fn frame_source(&self) -> FrameSource {
        if let Some(rect) = self.0.bounding_box() {
            FrameSource::Rect(rect)
        } else if self.0.is_root() {
            FrameSource::ViewBounds
        } else {
            FrameSource::Zero
        }
    }

    fn supports_any_action(&self, actions: &[Action]) -> bool {
        let data = self.0.data();
        if actions.iter().any(|&action| data.supports_action(action)) {
            return true;
        }
        self.0.filtered_parent(&filter).is_some_and(|parent| {
            let parent = parent.data();
            actions
                .iter()
                .any(|&action| parent.child_supports_action(action))
        })
    }

    pub(crate) fn has_non_scroll_action(&self) -> bool {
        self.supports_any_action(&NON_SCROLL_ACTIONS)
    }

    pub(crate) fn has_non_scroll_non_focus_action(&self) -> bool {
        self.supports_any_action(&NON_SCROLL_ACTIONS[1..])
    }

    pub(crate) fn can_be_focused(&self) -> bool {
        self.0.has_label()
            || self.0.toggled().is_some()
            || self.0.has_value()
            || self.0.numeric_value().is_some()
            || self.0.has_description()
            || self.has_non_scroll_action()
    }

    fn traits(&self) -> UIAccessibilityTraits {
        let mut traits = match self.0.role() {
            Role::Button
            | Role::DefaultButton
            | Role::DisclosureTriangle
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::Tab => unsafe { UIAccessibilityTraitButton },
            Role::Link => unsafe { UIAccessibilityTraitLink },
            Role::Image => unsafe { UIAccessibilityTraitImage },
            Role::Label => unsafe { UIAccessibilityTraitStaticText },
            Role::Heading => unsafe { UIAccessibilityTraitHeader },
            Role::Slider | Role::SpinButton => unsafe { UIAccessibilityTraitAdjustable },
            Role::SearchInput => unsafe { UIAccessibilityTraitSearchField },
            _ => unsafe { UIAccessibilityTraitNone },
        };

        if self.0.is_disabled() {
            traits |= unsafe { UIAccessibilityTraitNotEnabled };
        }

        if self.0.toggled().is_some() {
            traits |= toggle_button_trait();
        }

        if self.0.is_selected() == Some(true) {
            traits |= unsafe { UIAccessibilityTraitSelected };
        }

        if self.0.role() == Role::ProgressIndicator || self.0.live() != Live::Off {
            traits |= unsafe { UIAccessibilityTraitUpdatesFrequently };
        }

        if self.0.is_touch_transparent() {
            traits |= unsafe { UIAccessibilityTraitAllowsDirectInteraction };
        }

        traits
    }

    fn container_type(&self) -> UIAccessibilityContainerType {
        match self.0.role() {
            Role::Table | Role::Grid | Role::TreeGrid | Role::ListGrid => {
                UIAccessibilityContainerType::DataTable
            }
            Role::List | Role::ListBox | Role::DescriptionList | Role::Tree => {
                UIAccessibilityContainerType::List
            }
            Role::Article
            | Role::Banner
            | Role::Complementary
            | Role::ContentInfo
            | Role::Footer
            | Role::Form
            | Role::Main
            | Role::Navigation
            | Role::Region
            | Role::Search => UIAccessibilityContainerType::Landmark,
            Role::Group => UIAccessibilityContainerType::SemanticGroup,
            _ => UIAccessibilityContainerType::None,
        }
    }

    fn identifier(&self) -> Option<&str> {
        self.0.html_id().or_else(|| self.0.author_id())
    }
}

pub(crate) struct PlatformNodeIvars {
    context: Weak<Context>,
    node_id: FullNodeId,
}

declare_class!(
    #[derive(Debug)]
    pub(crate) struct PlatformNode;

    unsafe impl ClassType for PlatformNode {
        #[inherits(NSObject)]
        type Super = UIAccessibilityElement;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitNode";
    }

    impl DeclaredClass for PlatformNode {
        type Ivars = PlatformNodeIvars;
    }

    unsafe impl NSObjectProtocol for PlatformNode {}

    #[allow(non_snake_case)]
    unsafe impl PlatformNode {
        // Objective-C can't carry the ivars by value, so they come boxed.
        #[method_id(initWithAccessKitIvars:container:)]
        fn init_with_ivars(
            this: Allocated<Self>,
            ivars: *mut c_void,
            container: &AnyObject,
        ) -> Option<Retained<Self>> {
            // SAFETY: `init_args` boxed the ivars and gave up ownership of them.
            let ivars = unsafe { Box::from_raw(ivars.cast::<PlatformNodeIvars>()) };
            let this = this.set_ivars(*ivars);
            unsafe { msg_send_id![super(this), initWithAccessibilityContainer: container] }
        }

        #[method_id(accessibilityContainer)]
        fn container(&self) -> Option<Retained<AnyObject>> {
            self.resolve_container()
        }

        // Explicit no-op. The container is computed dynamically in the
        // `accessibilityContainer` getter. If we let UIAccessibilityElement's
        // implementation stash the init-time placeholder, internal UIKit
        // paths can return it and bypass our getter override.
        // See https://github.com/flutter/flutter/issues/54366.
        #[method(setAccessibilityContainer:)]
        fn set_container(&self, _container: Option<&AnyObject>) {}

        #[method(isAccessibilityElement)]
        fn is_element(&self) -> bool {
            self.resolve(|node| filter_for_is_accessibility_element(node) == FilterResult::Include)
                .unwrap_or(false)
        }

        #[method_id(accessibilityLabel)]
        fn label(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| {
                let wrapper = NodeWrapper(node);
                wrapper.label().map(|s| NSString::from_str(&s))
            })
            .flatten()
        }

        #[method_id(accessibilityHint)]
        fn hint(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| {
                let wrapper = NodeWrapper(node);
                wrapper.hint().map(|s| NSString::from_str(&s))
            })
            .flatten()
        }

        #[method_id(accessibilityValue)]
        fn value(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| {
                let wrapper = NodeWrapper(node);
                wrapper
                    .value()
                    .map(|v| NSString::from_str(&String::from(v)))
            })
            .flatten()
        }

        #[method_id(accessibilityAttributedValue)]
        fn attributed_value(&self) -> Option<Retained<NSAttributedString>> {
            self.resolve(attributed_value).flatten()
        }

        #[method(accessibilityTraits)]
        fn traits(&self) -> UIAccessibilityTraits {
            self.resolve(|node| NodeWrapper(node).traits())
                .unwrap_or(unsafe { UIAccessibilityTraitNone })
        }

        #[method(accessibilityFrame)]
        fn frame(&self) -> CGRect {
            self.resolve_with_context(|node, _, context| {
                let view = context.view.load()?;
                Some(match NodeWrapper(node).frame_source() {
                    FrameSource::Rect(rect) => to_cg_rect(&view, rect),
                    FrameSource::ViewBounds => to_screen_rect(&view, view.bounds()),
                    FrameSource::Zero => CGRect::ZERO,
                })
            })
            .flatten()
            .unwrap_or(CGRect::ZERO)
        }

        #[method_id(accessibilityLanguage)]
        fn language(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| node.language().map(NSString::from_str))
                .flatten()
        }

        #[method(accessibilityExpandedStatus)]
        fn expanded_status(&self) -> UIAccessibilityExpandedStatus {
            self.resolve(|node| match node.data().is_expanded() {
                Some(true) => UIAccessibilityExpandedStatus::Expanded,
                Some(false) => UIAccessibilityExpandedStatus::Collapsed,
                None => UIAccessibilityExpandedStatus::Unsupported,
            })
            .unwrap_or(UIAccessibilityExpandedStatus::Unsupported)
        }

        #[method(accessibilityActivate)]
        fn activate(&self) -> bool {
            self.resolve_with_context(|node, tree, context| {
                if !node.is_clickable(&filter) {
                    return false;
                }
                let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                    return false;
                };
                context.do_action(ActionRequest {
                    action: Action::Click,
                    target_tree,
                    target_node,
                    data: None,
                });
                true
            })
            .unwrap_or(false)
        }

        #[method(accessibilityIncrement)]
        fn increment(&self) {
            self.resolve_with_context(|node, tree, context| {
                if !node.supports_increment(&filter) {
                    return;
                }
                let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                    return;
                };
                context.do_action(ActionRequest {
                    action: Action::Increment,
                    target_tree,
                    target_node,
                    data: None,
                });
            });
        }

        #[method(accessibilityDecrement)]
        fn decrement(&self) {
            self.resolve_with_context(|node, tree, context| {
                if !node.supports_decrement(&filter) {
                    return;
                }
                let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                    return;
                };
                context.do_action(ActionRequest {
                    action: Action::Decrement,
                    target_tree,
                    target_node,
                    data: None,
                });
            });
        }

        #[method(accessibilityScroll:)]
        fn scroll(&self, direction: UIAccessibilityScrollDirection) -> Bool {
            // `UIAccessibilityScrollDirection` describes the direction the
            // scroll bar moves, while AccessKit's scroll actions describe the
            // direction the content (finger) moves, so the vertical cases are
            // inverted while the horizontal cases match directly.
            let action = match direction {
                UIAccessibilityScrollDirection::Right
                | UIAccessibilityScrollDirection::Previous => Action::ScrollRight,
                UIAccessibilityScrollDirection::Left | UIAccessibilityScrollDirection::Next => {
                    Action::ScrollLeft
                }
                UIAccessibilityScrollDirection::Up => Action::ScrollDown,
                UIAccessibilityScrollDirection::Down => Action::ScrollUp,
                _ => return Bool::NO,
            };
            self.resolve_with_context(|node, tree, context| {
                if !node.supports_action(action, &filter) {
                    return Bool::NO;
                }
                let Some((target_node, target_tree)) = tree.state().locate_node(node.id()) else {
                    return Bool::NO;
                };
                context.do_action(ActionRequest {
                    action,
                    target_tree,
                    target_node,
                    data: None,
                });
                Bool::YES
            })
            .unwrap_or(Bool::NO)
        }

        #[method_id(accessibilityElements)]
        fn elements(&self) -> Option<Retained<NSArray<NSObject>>> {
            self.resolve_with_context(|node, _, context| {
                // If this node is itself a leaf accessibility element, hide
                // its descendants — they contribute to the node's label, not
                // independent focus targets.
                if filter_for_is_accessibility_element(node) == FilterResult::Include {
                    return NSArray::new();
                }
                let children: Vec<Retained<NSObject>> = node
                    .filtered_children(&filter)
                    .filter_map(|child| context.get_or_create_platform_node(child.id()))
                    .map(PlatformNode::into_ns_object)
                    .collect();
                NSArray::from_vec(children)
            })
        }

        #[method(accessibilityContainerType)]
        fn container_type(&self) -> UIAccessibilityContainerType {
            self.resolve(|node| {
                let wrapper = NodeWrapper(node);
                wrapper.container_type()
            })
            .unwrap_or(UIAccessibilityContainerType::None)
        }

        #[method(accessibilityElementDidBecomeFocused)]
        fn element_did_become_focused(&self) {
            self.resolve_with_context(|node, _, context| {
                *context.platform_focus.borrow_mut() = Some(node.id());
            });
        }

        #[method(accessibilityElementDidLoseFocus)]
        fn element_did_lose_focus(&self) {
            self.resolve_with_context(|node, _, context| {
                let mut platform_focus = context.platform_focus.borrow_mut();
                if *platform_focus == Some(node.id()) {
                    *platform_focus = None;
                }
            });
        }

        #[method_id(accessibilityIdentifier)]
        fn identifier(&self) -> Option<Retained<NSString>> {
            self.resolve(|node| {
                let wrapper = NodeWrapper(node);
                wrapper.identifier().map(NSString::from_str)
            })
            .flatten()
        }
    }
);

impl PlatformNode {
    pub(crate) fn into_ns_object(this: Retained<Self>) -> Retained<NSObject> {
        let element = Retained::into_super(this);
        let responder = Retained::into_super(element);
        Retained::into_super(responder)
    }

    pub(crate) fn as_ns_object(&self) -> &NSObject {
        let element: &UIAccessibilityElement = self;
        let responder: &UIResponder = element;
        responder
    }

    pub(crate) fn into_any_object(this: Retained<Self>) -> Retained<AnyObject> {
        Retained::into_super(Self::into_ns_object(this))
    }

    pub(crate) fn new(context: &Rc<Context>, node_id: FullNodeId) -> Option<Retained<Self>> {
        let (ivars, container) = Self::init_args(context, node_id)?;
        let this = context.mtm.alloc::<Self>();
        Some(unsafe { msg_send_id![this, initWithAccessKitIvars: ivars, container: &*container] })
    }

    /// The ivars are leaked unless passed to `initWithAccessKitIvars:container:`.
    pub(crate) fn init_args(
        context: &Rc<Context>,
        node_id: FullNodeId,
    ) -> Option<(*mut c_void, Retained<AnyObject>)> {
        // UIAccessibilityElement's designated initializer is
        // `initWithAccessibilityContainer:`; plain `init` raises
        // NSInvalidArgumentException at runtime. Following Flutter's iOS
        // adapter, we pass the backing view as the init-time container
        // regardless of the node's real position in the tree, and report the
        // actual parent dynamically via the `accessibilityContainer` override.
        let view = context.view.load()?;
        let container = Retained::into_super(Retained::into_super(Retained::into_super(view)));
        let ivars = Box::new(PlatformNodeIvars {
            context: Rc::downgrade(context),
            node_id,
        });
        Some((Box::into_raw(ivars).cast(), container))
    }

    pub(crate) fn resolve<F, T>(&self, f: F) -> Option<T>
    where
        F: FnOnce(&NodeRef) -> T,
    {
        let context = self.ivars().context.upgrade()?;
        let tree = context.tree.borrow();
        let tree_state = tree.state();
        let node = tree_state.node_by_id(self.ivars().node_id)?;
        Some(f(&node))
    }

    pub(crate) fn resolve_with_context<F, T>(&self, f: F) -> Option<T>
    where
        F: FnOnce(&NodeRef, &Tree, &Rc<Context>) -> T,
    {
        let context = self.ivars().context.upgrade()?;
        let tree = context.tree.borrow();
        let tree_state = tree.state();
        let node = tree_state.node_by_id(self.ivars().node_id)?;
        Some(f(&node, &tree, &context))
    }

    fn resolve_container(&self) -> Option<Retained<AnyObject>> {
        let context = self.ivars().context.upgrade()?;
        let parent_id = {
            let tree = context.tree.borrow();
            let node = tree.state().node_by_id(self.ivars().node_id)?;
            node.parent().map(|p| p.id())
        };
        match parent_id {
            Some(parent_id) => context
                .get_or_create_platform_node(parent_id)
                .map(PlatformNode::into_any_object),
            None => {
                let view = context.view.load()?;
                Some(Retained::into_super(Retained::into_super(
                    Retained::into_super(view),
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::{Action, Node, NodeId, Rect, Toggled, TreeId, TreeInfo, TreeUpdate};

    const ROOT_ID: NodeId = NodeId(0);

    fn build_tree(nodes: Vec<(NodeId, Node)>) -> accesskit_consumer::Tree {
        let update = TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT_ID)),
            tree_id: TreeId::ROOT,
            focus: ROOT_ID,
        };
        accesskit_consumer::Tree::new(update, false)
    }

    fn with_single<F, R>(node: &Node, f: F) -> R
    where
        F: FnOnce(&NodeRef) -> R,
    {
        let tree = build_tree(vec![(ROOT_ID, node.clone())]);
        let state = tree.state();
        let tree_node = state.node_by_tree_local_id(ROOT_ID, TreeId::ROOT).unwrap();
        f(&tree_node)
    }

    fn wrapper_value(node: &Node) -> Option<Value> {
        with_single(node, |n| NodeWrapper(n).value())
    }

    fn wrapper_label(node: &Node) -> Option<String> {
        with_single(node, |n| NodeWrapper(n).label())
    }

    fn wrapper_hint(node: &Node) -> Option<String> {
        with_single(node, |n| NodeWrapper(n).hint())
    }

    fn node_traits(node: &Node) -> UIAccessibilityTraits {
        with_single(node, |n| NodeWrapper(n).traits())
    }

    fn node_container_type(node: &Node) -> UIAccessibilityContainerType {
        with_single(node, |n| NodeWrapper(n).container_type())
    }

    fn node_can_be_focused(nodes: Vec<(NodeId, Node)>, target: NodeId) -> bool {
        let tree = build_tree(nodes);
        let state = tree.state();
        let node = state.node_by_tree_local_id(target, TreeId::ROOT).unwrap();
        NodeWrapper(&node).can_be_focused()
    }

    fn wrapper_identifier(node: &Node) -> Option<String> {
        with_single(node, |n| NodeWrapper(n).identifier().map(String::from))
    }

    // ---- label ----

    #[test]
    fn label_when_it_comes_from_label() {
        let mut node = Node::new(Role::Button);
        node.set_label("OK");
        assert_eq!(wrapper_label(&node), Some("OK".into()));
    }

    #[test]
    fn label_when_it_comes_from_value() {
        let mut node = Node::new(Role::Label);
        node.set_value("Hello");
        assert_eq!(wrapper_label(&node), Some("Hello".into()));
    }

    #[test]
    fn label_absent() {
        let node = Node::new(Role::Button);
        assert_eq!(wrapper_label(&node), None);
    }

    // ---- hint ----

    #[test]
    fn hint_present() {
        let mut node = Node::new(Role::Button);
        node.set_description("Confirms the action");
        assert_eq!(wrapper_hint(&node), Some("Confirms the action".into()));
    }

    #[test]
    fn hint_absent() {
        let node = Node::new(Role::Button);
        assert_eq!(wrapper_hint(&node), None);
    }

    // ---- value ----

    #[test]
    fn value_toggled_true() {
        let mut node = Node::new(Role::CheckBox);
        node.set_toggled(Toggled::True);
        assert_eq!(wrapper_value(&node), Some(Value::Toggled(Toggled::True)));
    }

    #[test]
    fn value_toggled_false() {
        let mut node = Node::new(Role::CheckBox);
        node.set_toggled(Toggled::False);
        assert_eq!(wrapper_value(&node), Some(Value::Toggled(Toggled::False)));
    }

    #[test]
    fn value_toggled_mixed() {
        let mut node = Node::new(Role::CheckBox);
        node.set_toggled(Toggled::Mixed);
        assert_eq!(wrapper_value(&node), Some(Value::Toggled(Toggled::Mixed)));
    }

    #[test]
    fn value_text_string() {
        let mut node = Node::new(Role::TextInput);
        node.set_value("hello");
        assert_eq!(wrapper_value(&node), Some(Value::String("hello".into())));
    }

    #[test]
    fn value_is_none_when_value_is_for_label() {
        let mut node = Node::new(Role::Label);
        node.set_value("hello");
        assert!(wrapper_value(&node).is_none());
    }

    #[test]
    fn value_numeric() {
        let mut node = Node::new(Role::Slider);
        node.set_numeric_value(42.5);
        assert_eq!(wrapper_value(&node), Some(Value::Number(42.5)));
    }

    #[test]
    fn value_toggled_takes_priority() {
        let mut node = Node::new(Role::CheckBox);
        node.set_toggled(Toggled::True);
        node.set_value("ignored");
        node.set_numeric_value(99.0);
        assert_eq!(wrapper_value(&node), Some(Value::Toggled(Toggled::True)));
    }

    #[test]
    fn value_string_over_numeric() {
        let mut node = Node::new(Role::ProgressIndicator);
        node.set_value("text");
        node.set_numeric_value(1.0);
        assert_eq!(wrapper_value(&node), Some(Value::String("text".into())));
    }

    #[test]
    fn value_none() {
        let node = Node::new(Role::Button);
        assert_eq!(wrapper_value(&node), None);
    }

    // ---- String::from(Value) ----

    #[test]
    fn rendered_value_toggled_true_is_one() {
        assert_eq!(String::from(Value::Toggled(Toggled::True)), "1");
    }

    #[test]
    fn rendered_value_toggled_false_is_zero() {
        assert_eq!(String::from(Value::Toggled(Toggled::False)), "0");
    }

    #[test]
    fn rendered_value_toggled_mixed_is_two() {
        assert_eq!(String::from(Value::Toggled(Toggled::Mixed)), "2");
    }

    #[test]
    fn rendered_value_number_uses_display() {
        assert_eq!(String::from(Value::Number(42.5)), "42.5");
    }

    #[test]
    fn rendered_value_string_passthrough() {
        assert_eq!(String::from(Value::String("hello".into())), "hello");
    }

    // ---- can_be_focused ----

    #[test]
    fn focusable_button() {
        let mut node = Node::new(Role::Button);
        node.set_label("OK");
        node.add_action(Action::Click);
        assert!(node_can_be_focused(vec![(ROOT_ID, node)], ROOT_ID));
    }

    #[test]
    fn window_not_focusable() {
        let node = Node::new(Role::Window);
        assert!(!node_can_be_focused(vec![(ROOT_ID, node)], ROOT_ID));
    }

    // ---- traits ----

    #[test]
    fn traits_button() {
        let node = Node::new(Role::Button);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitButton } != 0);
    }

    #[test]
    fn traits_default_button() {
        let node = Node::new(Role::DefaultButton);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitButton } != 0);
    }

    #[test]
    fn traits_disclosure_triangle() {
        let node = Node::new(Role::DisclosureTriangle);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitButton } != 0);
    }

    #[test]
    fn traits_checkbox_is_button_and_toggle() {
        let mut node = Node::new(Role::CheckBox);
        node.set_toggled(Toggled::False);
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & toggle_button_trait() != 0);
    }

    #[test]
    fn traits_switch_is_button_and_toggle() {
        let mut node = Node::new(Role::Switch);
        node.set_toggled(Toggled::True);
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & toggle_button_trait() != 0);
    }

    #[test]
    fn traits_button_mapped_roles() {
        for role in [
            Role::RadioButton,
            Role::Switch,
            Role::MenuItemCheckBox,
            Role::MenuItemRadio,
            Role::Tab,
        ] {
            let node = Node::new(role);
            assert!(
                node_traits(&node) & unsafe { UIAccessibilityTraitButton } != 0,
                "role {role:?}",
            );
        }
    }

    #[test]
    fn traits_toggled_true_and_mixed_set_toggle_button() {
        for toggled in [Toggled::True, Toggled::Mixed] {
            let mut node = Node::new(Role::CheckBox);
            node.set_toggled(toggled);
            assert!(
                node_traits(&node) & toggle_button_trait() != 0,
                "toggled {toggled:?}",
            );
        }
    }

    #[test]
    fn traits_link() {
        let node = Node::new(Role::Link);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitLink } != 0);
    }

    #[test]
    fn traits_image() {
        let node = Node::new(Role::Image);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitImage } != 0);
    }

    #[test]
    fn traits_label() {
        let node = Node::new(Role::Label);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitStaticText } != 0);
    }

    #[test]
    fn traits_heading() {
        let node = Node::new(Role::Heading);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitHeader } != 0);
    }

    #[test]
    fn traits_slider() {
        let node = Node::new(Role::Slider);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitAdjustable } != 0);
    }

    #[test]
    fn traits_spin_button() {
        let node = Node::new(Role::SpinButton);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitAdjustable } != 0);
    }

    #[test]
    fn traits_search_input() {
        let node = Node::new(Role::SearchInput);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitSearchField } != 0);
    }

    #[test]
    fn traits_disabled() {
        let mut node = Node::new(Role::Button);
        node.set_disabled();
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitNotEnabled } != 0);
    }

    #[test]
    fn traits_selected() {
        let mut node = Node::new(Role::Tab);
        node.set_selected(true);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitSelected } != 0);
    }

    #[test]
    fn traits_selected_false_does_not_set_selected() {
        let mut node = Node::new(Role::Tab);
        node.set_selected(false);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitSelected } == 0);
    }

    #[test]
    fn traits_plain_button_has_no_modifiers() {
        let node = Node::new(Role::Button);
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & unsafe { UIAccessibilityTraitNotEnabled } == 0);
        assert!(t & unsafe { UIAccessibilityTraitSelected } == 0);
        assert!(t & toggle_button_trait() == 0);
        assert!(t & unsafe { UIAccessibilityTraitUpdatesFrequently } == 0);
        assert!(t & unsafe { UIAccessibilityTraitAllowsDirectInteraction } == 0);
    }

    #[test]
    fn traits_disabled_and_selected_accumulate() {
        let mut node = Node::new(Role::Button);
        node.set_disabled();
        node.set_selected(true);
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & unsafe { UIAccessibilityTraitNotEnabled } != 0);
        assert!(t & unsafe { UIAccessibilityTraitSelected } != 0);
    }

    #[test]
    fn traits_live_region() {
        let mut node = Node::new(Role::Label);
        node.set_live(Live::Polite);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitUpdatesFrequently } != 0);
    }

    #[test]
    fn traits_live_off_not_updating() {
        let mut node = Node::new(Role::Label);
        node.set_live(Live::Off);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitUpdatesFrequently } == 0);
    }

    #[test]
    fn traits_progress_indicator_updates_frequently() {
        let node = Node::new(Role::ProgressIndicator);
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitUpdatesFrequently } != 0);
    }

    #[test]
    fn traits_combined() {
        let mut node = Node::new(Role::CheckBox);
        node.set_toggled(Toggled::False);
        node.set_disabled();
        let t = node_traits(&node);
        assert!(t & unsafe { UIAccessibilityTraitButton } != 0);
        assert!(t & toggle_button_trait() != 0);
        assert!(t & unsafe { UIAccessibilityTraitNotEnabled } != 0);
    }

    #[test]
    fn traits_touch_transparent() {
        let mut node = Node::new(Role::Image);
        node.set_touch_transparent();
        assert!(node_traits(&node) & unsafe { UIAccessibilityTraitAllowsDirectInteraction } != 0);
    }

    #[test]
    fn traits_none_for_group() {
        let node = Node::new(Role::Group);
        assert_eq!(node_traits(&node), unsafe { UIAccessibilityTraitNone });
    }

    // ---- container_type ----

    #[test]
    fn container_type_data_table_roles() {
        for role in [Role::Table, Role::Grid, Role::TreeGrid, Role::ListGrid] {
            let node = Node::new(role);
            assert_eq!(
                node_container_type(&node),
                UIAccessibilityContainerType::DataTable,
                "role {role:?}",
            );
        }
    }

    #[test]
    fn container_type_list_roles() {
        for role in [Role::List, Role::ListBox, Role::DescriptionList, Role::Tree] {
            let node = Node::new(role);
            assert_eq!(
                node_container_type(&node),
                UIAccessibilityContainerType::List,
                "role {role:?}",
            );
        }
    }

    #[test]
    fn container_type_landmark_roles() {
        for role in [
            Role::Article,
            Role::Banner,
            Role::Complementary,
            Role::ContentInfo,
            Role::Footer,
            Role::Form,
            Role::Main,
            Role::Navigation,
            Role::Region,
            Role::Search,
        ] {
            let node = Node::new(role);
            assert_eq!(
                node_container_type(&node),
                UIAccessibilityContainerType::Landmark,
                "role {role:?}",
            );
        }
    }

    #[test]
    fn container_type_semantic_group_for_group() {
        let node = Node::new(Role::Group);
        assert_eq!(
            node_container_type(&node),
            UIAccessibilityContainerType::SemanticGroup,
        );
    }

    #[test]
    fn container_type_none_for_button() {
        let node = Node::new(Role::Button);
        assert_eq!(
            node_container_type(&node),
            UIAccessibilityContainerType::None,
        );
    }

    // ---- frame_source ----

    fn node_frame_source(nodes: Vec<(NodeId, Node)>, target: NodeId) -> FrameSource {
        let tree = build_tree(nodes);
        let state = tree.state();
        let node = state.node_by_tree_local_id(target, TreeId::ROOT).unwrap();
        NodeWrapper(&node).frame_source()
    }

    #[test]
    fn frame_source_uses_bounding_box_when_present() {
        let mut node = Node::new(Role::Button);
        node.set_bounds(Rect {
            x0: 1.0,
            y0: 2.0,
            x1: 3.0,
            y1: 4.0,
        });
        assert_eq!(
            node_frame_source(vec![(ROOT_ID, node)], ROOT_ID),
            FrameSource::Rect(Rect {
                x0: 1.0,
                y0: 2.0,
                x1: 3.0,
                y1: 4.0,
            }),
        );
    }

    #[test]
    fn frame_source_root_without_bounds_uses_view_bounds() {
        let node = Node::new(Role::Window);
        assert_eq!(
            node_frame_source(vec![(ROOT_ID, node)], ROOT_ID),
            FrameSource::ViewBounds,
        );
    }

    #[test]
    fn frame_source_non_root_without_bounds_is_zero() {
        const CHILD_ID: NodeId = NodeId(1);
        let mut root = Node::new(Role::Window);
        root.set_children(vec![CHILD_ID]);
        let child = Node::new(Role::Button);
        assert_eq!(
            node_frame_source(vec![(ROOT_ID, root), (CHILD_ID, child)], CHILD_ID),
            FrameSource::Zero,
        );
    }

    #[test]
    fn frame_source_bounding_box_takes_priority_on_root() {
        let mut node = Node::new(Role::Window);
        node.set_bounds(Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 10.0,
            y1: 10.0,
        });
        assert!(matches!(
            node_frame_source(vec![(ROOT_ID, node)], ROOT_ID),
            FrameSource::Rect(_),
        ));
    }

    // ---- identifier ----

    #[test]
    fn identifier_from_html_id() {
        let mut node = Node::new(Role::Button);
        node.set_html_id("html-btn1");
        assert_eq!(wrapper_identifier(&node), Some("html-btn1".into()));
    }

    #[test]
    fn identifier_from_author_id() {
        let mut node = Node::new(Role::Button);
        node.set_author_id("native-btn1");
        assert_eq!(wrapper_identifier(&node), Some("native-btn1".into()));
    }

    #[test]
    fn html_id_takes_precedence_over_author_id_for_identifier() {
        let mut node = Node::new(Role::Button);
        node.set_author_id("native-btn1");
        node.set_html_id("html-btn1");
        assert_eq!(wrapper_identifier(&node), Some("html-btn1".into()));
    }

    #[test]
    fn identifier_absent() {
        let node = Node::new(Role::Button);
        assert!(wrapper_identifier(&node).is_none());
    }
}
