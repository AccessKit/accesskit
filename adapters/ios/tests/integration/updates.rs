// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{Node, NodeId, Role};
use objc2_foundation::{NSObject, ns_string};
use objc2_ui_kit::{NSObjectUIAccessibility, NSObjectUIAccessibilityAction};

use crate::accessibility_tree::AccessibilityTree;
use crate::fixtures::*;
use crate::harness::{Test, tests};
use crate::util::*;

pub const TESTS: &[Test] = tests![
    added_nodes_are_exposed,
    a_changed_node_keeps_its_element,
    removed_nodes_leave_inert_elements,
    updates_are_ignored_before_activation,
    a_placeholder_is_exposed_until_the_tree_is_available,
];

fn labels(element: &NSObject) -> Vec<Option<String>> {
    element
        .children()
        .iter()
        .map(|child| unsafe { child.accessibilityLabel() }.map(|label| label.to_string()))
        .collect()
}

fn added_nodes_are_exposed() {
    const BUTTON_1_ID: NodeId = NodeId(1);
    const BUTTON_2_ID: NodeId = NodeId(2);
    let mut root = Node::new(Role::Window);
    root.set_children(vec![BUTTON_1_ID]);
    let (view, _) = host(full_update(vec![
        (ROOT_ID, root.clone()),
        (BUTTON_1_ID, button("One")),
    ]));
    let root_element = view.single_child();
    assert_eq!(labels(&root_element), [Some("One".into())]);

    root.push_child(BUTTON_2_ID);
    view.adapter()
        .update_if_active(|| partial_update(vec![(ROOT_ID, root), (BUTTON_2_ID, button("Two"))]))
        .unwrap()
        .raise();
    assert_eq!(
        labels(&root_element),
        [Some("One".into()), Some("Two".into())]
    );
    assert_eq!(
        root_element.find("Two").container().as_ref(),
        Some(&root_element)
    );
}

fn a_changed_node_keeps_its_element() {
    let (view, _) = host(settings_tree());
    let heading = view.find("Settings");
    let mut renamed = Node::new(Role::Heading);
    renamed.set_label("Preferences");
    view.adapter()
        .update_if_active(|| partial_update(vec![(HEADING_ID, renamed)]))
        .unwrap()
        .raise();
    assert_eq!(
        unsafe { heading.accessibilityLabel() }.as_deref(),
        Some(ns_string!("Preferences"))
    );
    assert_eq!(view.find("Preferences"), heading);
}

fn removed_nodes_leave_inert_elements() {
    let (view, actions) = host(settings_tree());
    let root_element = view.single_child();
    let save = root_element.find("Save");

    let mut root = Node::new(Role::Window);
    root.set_children(vec![HEADING_ID]);
    view.adapter()
        .update_if_active(|| partial_update(vec![(ROOT_ID, root)]))
        .unwrap()
        .raise();

    assert_eq!(labels(&root_element), [Some("Settings".into())]);
    assert!(!unsafe { save.isAccessibilityElement() });
    assert_eq!(unsafe { save.accessibilityLabel() }, None);
    assert!(save.container().is_none());
    assert!(!unsafe { save.accessibilityActivate() });
    assert_eq!(actions.take(), []);
}

fn updates_are_ignored_before_activation() {
    let (view, _) = host(settings_tree());
    let events = view
        .adapter()
        .update_if_active(|| panic!("update requested while inactive"));
    assert!(events.is_none());
    view.find("Save");
}

fn a_placeholder_is_exposed_until_the_tree_is_available() {
    let view = AdapterView::new(InitialTree(None), NoActions);
    let placeholder = view.single_child();
    assert!(placeholder.children().is_empty());
    assert_eq!(unsafe { placeholder.accessibilityLabel() }, None);

    view.adapter()
        .update_if_active(settings_tree)
        .unwrap()
        .raise();
    let root = view.single_child();
    assert_ne!(root, placeholder);
    root.find("Save");
}
