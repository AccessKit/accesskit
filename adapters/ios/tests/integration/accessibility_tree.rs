// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{ClassType, msg_send_id};
use std::ptr::null_mut;

use objc2_foundation::{CGPoint, NSObject, NSObjectProtocol};
use objc2_ui_kit::{
    NSObjectUIAccessibility, NSObjectUIAccessibilityContainer, UIAccessibilityElement,
};

use crate::util::mtm;

pub trait AccessibilityTree {
    fn children(&self) -> Vec<Retained<NSObject>>;
    fn single_child(&self) -> Retained<NSObject>;
    fn find(&self, label: &str) -> Retained<NSObject>;
    fn container(&self) -> Option<Retained<NSObject>>;
    // TODO: Use `NSObjectUIAccessibilityHitTest` once we update to objc2 0.6
    fn hit_test(&self, point: CGPoint) -> Option<Retained<NSObject>>;
}

impl AccessibilityTree for NSObject {
    fn children(&self) -> Vec<Retained<NSObject>> {
        let Some(elements) = (unsafe { self.accessibilityElements(mtm()) }) else {
            return Vec::new();
        };
        elements.iter().map(as_ns_object).collect()
    }

    fn single_child(&self) -> Retained<NSObject> {
        let mut children = self.children();
        assert_eq!(children.len(), 1, "expected exactly one child");
        children.pop().unwrap()
    }

    fn find(&self, label: &str) -> Retained<NSObject> {
        find_descendant(self, label).unwrap_or_else(|| panic!("no element labelled {label:?}"))
    }

    fn container(&self) -> Option<Retained<NSObject>> {
        assert!(self.isKindOfClass(UIAccessibilityElement::class()));
        let element = unsafe { &*(self as *const NSObject as *const UIAccessibilityElement) };
        unsafe { element.accessibilityContainer() }.map(|container| as_ns_object(&container))
    }

    fn hit_test(&self, point: CGPoint) -> Option<Retained<NSObject>> {
        let no_event: *mut AnyObject = null_mut();
        unsafe { msg_send_id![self, accessibilityHitTest: point, withEvent: no_event] }
    }
}

fn find_descendant(element: &NSObject, label: &str) -> Option<Retained<NSObject>> {
    element.children().into_iter().find_map(|child| {
        let child_label = unsafe { child.accessibilityLabel() };
        if child_label.is_some_and(|child_label| child_label.to_string() == label) {
            Some(child)
        } else {
            find_descendant(&child, label)
        }
    })
}

fn as_ns_object(object: &AnyObject) -> Retained<NSObject> {
    let object = unsafe { Retained::retain(object as *const AnyObject as *mut NSObject) }.unwrap();
    assert!(object.isKindOfClass(NSObject::class()));
    object
}
