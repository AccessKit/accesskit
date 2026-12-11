// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::Color;
use accesskit_consumer::NodeRef;
use objc2::{Message, rc::Retained, runtime::AnyObject};
use objc2_foundation::{
    CGFloat, NSAttributedString, NSAttributedStringKey, NSDictionary, NSMutableAttributedString,
    NSMutableDictionary, NSNumber, NSString,
};
use objc2_ui_kit::{
    NSFontAttributeName, NSForegroundColorAttributeName, NSStrikethroughStyleAttributeName,
    NSUnderlineStyle, NSUnderlineStyleAttributeName, UIAccessibilitySpeechAttributeLanguage,
    UIColor, UIFont, UIFontDescriptor, UIFontDescriptorSymbolicTraits,
    UIFontDescriptorTraitsAttribute, UIFontSymbolicTrait,
};

type Attributes = NSMutableDictionary<NSAttributedStringKey, AnyObject>;

pub(crate) fn attributed_value(node: &NodeRef) -> Option<Retained<NSAttributedString>> {
    if !node.supports_text_ranges() || node.is_password_input() || node.label_comes_from_value() {
        return None;
    }
    let range = node.document_range();
    if node.value().is_some_and(|value| value != range.text()) {
        return None;
    }

    let default_font = unsafe { UIFont::systemFontOfSize(UIFont::systemFontSize()) };
    let mut has_attributes = false;
    let mut result = NSMutableAttributedString::new();
    range.traverse_text::<_, ()>(|node, text| {
        let mut attributes = attributes(node);
        let font = font(node);
        has_attributes |= !text.is_empty() && (!attributes.is_empty() || font != default_font);
        // UIKit ignores the lines of text that has no font, and VoiceOver
        // reports a whole new font where text with one meets text without.
        attributes.insert_id(unsafe { NSFontAttributeName }, into_object(font));
        let text = NSString::from_str(text);
        unsafe {
            let part = NSAttributedString::new_with_attributes(&text, &attributes);
            result.appendAttributedString(&part);
        }
        None
    });
    has_attributes.then(|| Retained::into_super(result))
}

fn attributes(node: &NodeRef) -> Retained<Attributes> {
    let mut attributes = Attributes::new();
    if node.underline().is_some() {
        attributes.insert_id(unsafe { NSUnderlineStyleAttributeName }, single_line());
    }
    if node.strikethrough().is_some() {
        attributes.insert_id(unsafe { NSStrikethroughStyleAttributeName }, single_line());
    }
    if let Some(color) = node.foreground_color() {
        attributes.insert_id(
            unsafe { NSForegroundColorAttributeName },
            into_object(ui_color(color)),
        );
    }
    if let Some(language) = node.language().filter(|language| !language.is_empty()) {
        attributes.insert_id(
            unsafe { UIAccessibilitySpeechAttributeLanguage },
            into_object(NSString::from_str(language)),
        );
    }
    attributes
}

fn font(node: &NodeRef) -> Retained<UIFont> {
    let family = node.font_family().filter(|family| !family.is_empty());
    let size = node.font_size().filter(|size| *size > 0.0);
    let mut traits = UIFontDescriptorSymbolicTraits::empty();
    if node.font_weight().is_some_and(|weight| weight >= 700.0) {
        traits |= UIFontDescriptorSymbolicTraits::UIFontDescriptorTraitBold;
    }
    if node.is_italic() {
        traits |= UIFontDescriptorSymbolicTraits::UIFontDescriptorTraitItalic;
    }
    unsafe {
        let size = size.map_or_else(|| UIFont::systemFontSize(), CGFloat::from);
        // UI toolkits can synthesize the bold or italic face a family lacks.
        family
            .and_then(family_descriptor)
            .map(|descriptor| font_with_traits(&descriptor, traits, size))
            .filter(|font| font.fontDescriptor().symbolicTraits().contains(traits))
            .unwrap_or_else(|| {
                let descriptor = UIFont::systemFontOfSize(size).fontDescriptor();
                font_with_traits(&descriptor, traits, size)
            })
    }
}

fn font_with_traits(
    descriptor: &UIFontDescriptor,
    traits: UIFontDescriptorSymbolicTraits,
    size: CGFloat,
) -> Retained<UIFont> {
    unsafe {
        if traits.is_empty() {
            return UIFont::fontWithDescriptor_size(descriptor, size);
        }
        // `fontDescriptorWithSymbolicTraits:` fails for some families that
        // have the requested face, such as Avenir Next Condensed.
        let traits = NSDictionary::from_vec(
            &[UIFontSymbolicTrait],
            vec![into_object(NSNumber::new_u32(traits.0))],
        );
        let attributes = NSDictionary::from_vec(
            &[UIFontDescriptorTraitsAttribute],
            vec![into_object(traits)],
        );
        let descriptor = descriptor.fontDescriptorByAddingAttributes(&attributes);
        UIFont::fontWithDescriptor_size(&descriptor, size)
    }
}

/// UIKit would replace an unknown family with another one, which assistive
/// technologies would then report.
fn family_descriptor(family: &str) -> Option<Retained<UIFontDescriptor>> {
    let family = NSString::from_str(family);
    unsafe {
        (!UIFont::fontNamesForFamilyName(&family).is_empty())
            .then(|| UIFontDescriptor::new().fontDescriptorWithFamily(&family))
    }
}

fn ui_color(color: Color) -> Retained<UIColor> {
    let channel = |channel: u8| CGFloat::from(channel) / 255.0;
    unsafe {
        UIColor::colorWithRed_green_blue_alpha(
            channel(color.red),
            channel(color.green),
            channel(color.blue),
            channel(color.alpha),
        )
    }
}

fn single_line() -> Retained<AnyObject> {
    into_object(NSNumber::new_isize(NSUnderlineStyle::Single.0))
}

fn into_object<T: Message>(object: Retained<T>) -> Retained<AnyObject> {
    // SAFETY: Every Objective-C object is an `AnyObject`.
    unsafe { Retained::cast(object) }
}
