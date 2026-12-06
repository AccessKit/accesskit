// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{Action, Node, NodeId, Role};
use objc2_ui_kit::{
    NSObjectUIAccessibilityAction, NSObjectUIAccessibilityFocus, UIAccessibilityScrollDirection,
};

use crate::accessibility_tree::AccessibilityTree;
use crate::fixtures::*;
use crate::harness::{Test, tests};
use crate::util::*;

pub const TESTS: &[Test] = tests![
    activating_an_element_clicks_it,
    activating_an_element_without_click_is_refused,
    adjustable_elements_increment_and_decrement,
    scrolling_requests_only_supported_scroll_actions,
    voiceover_focus_does_not_move_application_focus,
];

fn activating_an_element_clicks_it() {
    let (view, actions) = host(settings_tree());
    assert!(unsafe { view.find("Save").accessibilityActivate() });
    assert!(unsafe { view.find("Wi-Fi").accessibilityActivate() });
    assert_eq!(
        actions.take(),
        [
            request(Action::Click, SAVE_ID),
            request(Action::Click, WIFI_ID)
        ]
    );
}

fn activating_an_element_without_click_is_refused() {
    let (view, actions) = host(settings_tree());
    assert!(!unsafe { view.find("Settings").accessibilityActivate() });
    assert!(!unsafe { view.find("Volume").accessibilityActivate() });
    assert_eq!(actions.take(), []);
}

fn adjustable_elements_increment_and_decrement() {
    let (view, actions) = host(settings_tree());
    let volume = view.find("Volume");
    unsafe {
        volume.accessibilityIncrement();
        volume.accessibilityDecrement();
        view.find("Save").accessibilityIncrement();
    }
    assert_eq!(
        actions.take(),
        [
            request(Action::Increment, VOLUME_ID),
            request(Action::Decrement, VOLUME_ID),
        ]
    );
}

fn scrolling_requests_only_supported_scroll_actions() {
    const LIST_ID: NodeId = NodeId(1);
    let mut root = Node::new(Role::Window);
    root.set_children(vec![LIST_ID]);
    let mut list = Node::new(Role::ScrollView);
    list.set_label("Messages");
    list.add_action(Action::ScrollDown);
    list.add_action(Action::ScrollRight);
    let (view, actions) = host(full_update(vec![(ROOT_ID, root), (LIST_ID, list)]));
    let list = view.find("Messages");

    unsafe {
        assert!(list.accessibilityScroll(UIAccessibilityScrollDirection::Up));
        assert!(list.accessibilityScroll(UIAccessibilityScrollDirection::Right));
        assert!(!list.accessibilityScroll(UIAccessibilityScrollDirection::Down));
        assert!(!list.accessibilityScroll(UIAccessibilityScrollDirection::Left));
    }
    assert_eq!(
        actions.take(),
        [
            request(Action::ScrollDown, LIST_ID),
            request(Action::ScrollRight, LIST_ID),
        ]
    );
}

fn voiceover_focus_does_not_move_application_focus() {
    let (view, actions) = host(settings_tree());
    unsafe { view.find("Save").accessibilityElementDidBecomeFocused() };
    assert_eq!(actions.take(), []);
}
