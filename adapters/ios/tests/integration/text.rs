// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit_ios::{TextPosition, TextRange};
use objc2::rc::Retained;
use objc2_foundation::{MainThreadMarker, NSCopying};
use objc2_ui_kit::{UITextPosition, UITextRange};

use crate::harness::{Test, tests};

pub const TESTS: &[Test] = tests![
    foreign_positions_have_no_index,
    ranges_expose_their_start_and_end,
    copies_preserve_the_range,
];

fn foreign_positions_have_no_index() {
    let mtm = MainThreadMarker::new().unwrap();
    let position: Retained<UITextPosition> = unsafe { UITextPosition::new(mtm) };
    assert_eq!(TextPosition::index(&position), None);
    let range: Retained<UITextRange> = unsafe { UITextRange::new(mtm) };
    assert_eq!(TextRange::range(&range), None);
}

fn ranges_expose_their_start_and_end() {
    let range = TextRange::new(MainThreadMarker::new().unwrap(), 1..4);
    let range: &UITextRange = &range;
    unsafe {
        assert_eq!(TextPosition::index(&range.start()), Some(1));
        assert_eq!(TextPosition::index(&range.end()), Some(4));
        assert!(!range.isEmpty());
    }
}

fn copies_preserve_the_range() {
    let range = TextRange::new(MainThreadMarker::new().unwrap(), 2..4);
    assert_eq!(TextRange::range(&range.copy()), Some(2..4));
}
