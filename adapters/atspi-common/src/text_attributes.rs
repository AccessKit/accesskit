// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{Color, TextAlign, TextDecorationStyle};
use accesskit_consumer::NodeRef;
use std::collections::HashMap;

trait AttributeValue {
    fn to_attribute_string(&self) -> String;
}

impl AttributeValue for &str {
    fn to_attribute_string(&self) -> String {
        (*self).into()
    }
}

impl AttributeValue for f32 {
    fn to_attribute_string(&self) -> String {
        self.to_string()
    }
}

impl AttributeValue for Color {
    fn to_attribute_string(&self) -> String {
        format!("{},{},{}", self.red, self.green, self.blue)
    }
}

impl AttributeValue for TextAlign {
    fn to_attribute_string(&self) -> String {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
            Self::Justify => "fill",
        }
        .into()
    }
}

#[derive(PartialEq)]
struct Italic;

impl AttributeValue for Italic {
    fn to_attribute_string(&self) -> String {
        "italic".into()
    }
}

#[derive(PartialEq)]
struct Strikethrough;

impl AttributeValue for Strikethrough {
    fn to_attribute_string(&self) -> String {
        "true".into()
    }
}

#[derive(PartialEq)]
enum Underline {
    Single,
    Double,
}

impl AttributeValue for Underline {
    fn to_attribute_string(&self) -> String {
        match self {
            Self::Single => "single",
            Self::Double => "double",
        }
        .into()
    }
}

#[derive(PartialEq)]
enum Invalid {
    Spelling,
    Grammar,
}

impl AttributeValue for Invalid {
    fn to_attribute_string(&self) -> String {
        match self {
            Self::Spelling => "spelling",
            Self::Grammar => "grammar",
        }
        .into()
    }
}

fn style(node: &NodeRef) -> Option<Italic> {
    node.is_italic().then_some(Italic)
}

fn strikethrough(node: &NodeRef) -> Option<Strikethrough> {
    node.strikethrough().map(|_| Strikethrough)
}

fn underline(node: &NodeRef) -> Option<Underline> {
    node.underline().map(|underline| match underline.style {
        TextDecorationStyle::Double => Underline::Double,
        _ => Underline::Single,
    })
}

fn invalid(node: &NodeRef) -> Option<Invalid> {
    if node.is_spelling_error() {
        Some(Invalid::Spelling)
    } else if node.is_grammar_error() {
        Some(Invalid::Grammar)
    } else {
        None
    }
}

macro_rules! text_attributes {
    ($(($name:literal, $getter:path)),+) => {
        pub(crate) fn text_attribute(node: &NodeRef, name: &str) -> Option<String> {
            match name {
                $($name => $getter(node).map(|value| value.to_attribute_string()),)+
                _ => None,
            }
        }

        pub(crate) fn text_attributes(
            node: &NodeRef,
            defaults: Option<&NodeRef>,
        ) -> HashMap<&'static str, String> {
            let mut result = HashMap::new();
            $({
                let value = $getter(node);
                if defaults.is_none_or(|defaults| $getter(defaults) != value) {
                    if let Some(value) = value {
                        result.insert($name, value.to_attribute_string());
                    }
                }
            })+
            result
        }

        pub(crate) fn text_attributes_differ(old_node: &NodeRef, new_node: &NodeRef) -> bool {
            $(if $getter(old_node) != $getter(new_node) {
                return true;
            })+
            false
        }
    };
}

text_attributes! {
    ("family-name", NodeRef::font_family),
    ("size", NodeRef::font_size),
    ("weight", NodeRef::font_weight),
    ("style", style),
    ("strikethrough", strikethrough),
    ("underline", underline),
    ("bg-color", NodeRef::background_color),
    ("fg-color", NodeRef::foreground_color),
    ("language", NodeRef::language),
    ("justification", NodeRef::text_align),
    ("invalid", invalid)
}

pub(crate) fn changed_children_differ_from_neighbors(
    parent: &NodeRef,
    other_parent: &NodeRef,
    text_root: &NodeRef,
) -> bool {
    let child_ids = parent.data().children();
    let other_child_ids = other_parent.data().children();
    let common_prefix_len = child_ids
        .iter()
        .zip(other_child_ids)
        .take_while(|(id, other_id)| id == other_id)
        .count();
    let common_suffix_len = child_ids[common_prefix_len..]
        .iter()
        .rev()
        .zip(other_child_ids[common_prefix_len..].iter().rev())
        .take_while(|(id, other_id)| id == other_id)
        .count();
    parent
        .child_ids()
        .skip(common_prefix_len)
        .take(child_ids.len() - common_prefix_len - common_suffix_len)
        .filter_map(|id| parent.tree_state.node_by_id(id))
        .any(|child| {
            child
                .preceding_text_runs(text_root)
                .next()
                .is_some_and(|neighbor| text_attributes_differ(&child, &neighbor))
                || child
                    .following_text_runs(text_root)
                    .next()
                    .is_some_and(|neighbor| text_attributes_differ(&child, &neighbor))
        })
}
