// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from Chromium's accessibility abstraction.
// Copyright 2018 The Chromium Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

use accesskit::{Color, VerticalOffset};
use accesskit_consumer::{NodeRef, TextRange};
use jni::{Env, errors::Result, jni_sig, jni_str, objects::JObject, sys::jint};

const TYPEFACE_BOLD: jint = 1;
const TYPEFACE_ITALIC: jint = 2;

const SUGGESTION_FLAG_MISSPELLED: jint = 0x2;
const SUGGESTION_FLAG_GRAMMAR_ERROR: jint = 0x8;

const SPAN_FLAGS: jint = 0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Span<S = String> {
    AbsoluteSize(jint),
    Style(jint),
    Underline,
    Strikethrough,
    Subscript,
    Superscript,
    ForegroundColor(jint),
    BackgroundColor(jint),
    Typeface(S),
    Locale(S),
    Suggestion(jint),
}

impl Span<&str> {
    fn into_owned(self) -> Span {
        match self {
            Self::AbsoluteSize(size) => Span::AbsoluteSize(size),
            Self::Style(style) => Span::Style(style),
            Self::Underline => Span::Underline,
            Self::Strikethrough => Span::Strikethrough,
            Self::Subscript => Span::Subscript,
            Self::Superscript => Span::Superscript,
            Self::ForegroundColor(color) => Span::ForegroundColor(color),
            Self::BackgroundColor(color) => Span::BackgroundColor(color),
            Self::Typeface(family) => Span::Typeface(family.into()),
            Self::Locale(language) => Span::Locale(language.into()),
            Self::Suggestion(flags) => Span::Suggestion(flags),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SpanRange {
    pub(crate) span: Span,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

fn to_android_color(color: Color) -> jint {
    (((color.alpha as u32) << 24)
        | ((color.red as u32) << 16)
        | ((color.green as u32) << 8)
        | (color.blue as u32)) as jint
}

fn add_node_spans<'a>(node: &NodeRef<'a>, spans: &mut Vec<Span<&'a str>>) {
    if let Some(size) = node.font_size() {
        if size >= 0.0 {
            spans.push(Span::AbsoluteSize(size.round() as jint));
        }
    }
    if node.font_weight().is_some_and(|weight| weight >= 700.0) {
        spans.push(Span::Style(TYPEFACE_BOLD));
    }
    if node.is_italic() {
        spans.push(Span::Style(TYPEFACE_ITALIC));
    }
    if node.underline().is_some() {
        spans.push(Span::Underline);
    }
    if node.strikethrough().is_some() {
        spans.push(Span::Strikethrough);
    }
    match node.vertical_offset() {
        Some(VerticalOffset::Subscript) => spans.push(Span::Subscript),
        Some(VerticalOffset::Superscript) => spans.push(Span::Superscript),
        None => (),
    }
    if let Some(color) = node.foreground_color() {
        spans.push(Span::ForegroundColor(to_android_color(color)));
    }
    if let Some(color) = node.background_color() {
        spans.push(Span::BackgroundColor(to_android_color(color)));
    }
    if let Some(family) = node.font_family().filter(|family| !family.is_empty()) {
        spans.push(Span::Typeface(family));
    }
    if let Some(language) = node.language().filter(|language| !language.is_empty()) {
        spans.push(Span::Locale(language));
    }
    if node.is_spelling_error() {
        spans.push(Span::Suggestion(SUGGESTION_FLAG_MISSPELLED));
    }
    if node.is_grammar_error() {
        spans.push(Span::Suggestion(SUGGESTION_FLAG_GRAMMAR_ERROR));
    }
}

pub(crate) fn compute_spans(range: &TextRange) -> (Vec<SpanRange>, usize) {
    let mut result = Vec::<SpanRange>::new();
    let mut node_spans = Vec::new();
    let mut extendable = Vec::<(Span<&str>, usize)>::new();
    let mut next_extendable = Vec::new();
    let mut offset = 0;
    range.traverse_text::<_, ()>(|node, text| {
        let length = text.encode_utf16().count();
        if length == 0 {
            return None;
        }
        let end = offset + length;
        next_extendable.clear();
        add_node_spans(node, &mut node_spans);
        for span in node_spans.drain(..) {
            let index = if let Some((_, index)) = extendable.iter().find(|(s, _)| *s == span) {
                result[*index].end = end;
                *index
            } else {
                result.push(SpanRange {
                    span: span.into_owned(),
                    start: offset,
                    end,
                });
                result.len() - 1
            };
            next_extendable.push((span, index));
        }
        core::mem::swap(&mut extendable, &mut next_extendable);
        offset = end;
        None
    });
    (result, offset)
}

fn new_span<'local>(env: &mut Env<'local>, span: &Span) -> Result<JObject<'local>> {
    match span {
        Span::AbsoluteSize(size) => env.new_object(
            jni_str!("android/text/style/AbsoluteSizeSpan"),
            jni_sig!("(I)V"),
            &[(*size).into()],
        ),
        Span::Style(style) => env.new_object(
            jni_str!("android/text/style/StyleSpan"),
            jni_sig!("(I)V"),
            &[(*style).into()],
        ),
        Span::Underline => env.new_object(
            jni_str!("android/text/style/UnderlineSpan"),
            jni_sig!("()V"),
            &[],
        ),
        Span::Strikethrough => env.new_object(
            jni_str!("android/text/style/StrikethroughSpan"),
            jni_sig!("()V"),
            &[],
        ),
        Span::Subscript => env.new_object(
            jni_str!("android/text/style/SubscriptSpan"),
            jni_sig!("()V"),
            &[],
        ),
        Span::Superscript => env.new_object(
            jni_str!("android/text/style/SuperscriptSpan"),
            jni_sig!("()V"),
            &[],
        ),
        Span::ForegroundColor(color) => env.new_object(
            jni_str!("android/text/style/ForegroundColorSpan"),
            jni_sig!("(I)V"),
            &[(*color).into()],
        ),
        Span::BackgroundColor(color) => env.new_object(
            jni_str!("android/text/style/BackgroundColorSpan"),
            jni_sig!("(I)V"),
            &[(*color).into()],
        ),
        Span::Typeface(family) => {
            let family = env.new_string(family)?;
            env.new_object(
                jni_str!("android/text/style/TypefaceSpan"),
                jni_sig!("(Ljava/lang/String;)V"),
                &[(&family).into()],
            )
        }
        Span::Locale(language) => {
            let language = env.new_string(language)?;
            let locale = env
                .call_static_method(
                    jni_str!("java/util/Locale"),
                    jni_str!("forLanguageTag"),
                    jni_sig!("(Ljava/lang/String;)Ljava/util/Locale;"),
                    &[(&language).into()],
                )?
                .l()?;
            env.new_object(
                jni_str!("android/text/style/LocaleSpan"),
                jni_sig!("(Ljava/util/Locale;)V"),
                &[(&locale).into()],
            )
        }
        Span::Suggestion(flags) => {
            let locale = env
                .call_static_method(
                    jni_str!("java/util/Locale"),
                    jni_str!("getDefault"),
                    jni_sig!("()Ljava/util/Locale;"),
                    &[],
                )?
                .l()?;
            let suggestions =
                env.new_object_array(0, jni_str!("java/lang/String"), JObject::null())?;
            env.new_object(
                jni_str!("android/text/style/SuggestionSpan"),
                jni_sig!("(Ljava/util/Locale;[Ljava/lang/String;I)V"),
                &[(&locale).into(), (&suggestions).into(), (*flags).into()],
            )
        }
    }
}

pub(crate) fn new_char_sequence<'local>(
    env: &mut Env<'local>,
    text: &str,
    spans: &[SpanRange],
) -> Result<JObject<'local>> {
    let text = env.new_string(text)?;
    if spans.is_empty() {
        return Ok(text.into());
    }
    let spannable = env.new_object(
        jni_str!("android/text/SpannableString"),
        jni_sig!("(Ljava/lang/CharSequence;)V"),
        &[(&text).into()],
    )?;
    for span in spans {
        // A long text can have more spans than the JVM allows local references.
        env.with_local_frame(4, |env| -> Result<()> {
            let object = new_span(env, &span.span)?;
            env.call_method(
                &spannable,
                jni_str!("setSpan"),
                jni_sig!("(Ljava/lang/Object;III)V"),
                &[
                    (&object).into(),
                    (span.start as jint).into(),
                    (span.end as jint).into(),
                    SPAN_FLAGS.into(),
                ],
            )?;
            Ok(())
        })?;
    }
    Ok(spannable)
}

#[cfg(test)]
mod tests {
    use accesskit::{
        Color, Node, NodeId, Role, TextDecoration, TextDecorationStyle, TreeId, TreeInfo,
        TreeUpdate,
    };
    use accesskit_consumer::Tree;

    use super::*;

    const RED: Color = Color {
        red: 255,
        green: 0,
        blue: 0,
        alpha: 255,
    };

    fn text_run(text: &str) -> Node {
        let mut node = Node::new(Role::TextRun);
        node.set_value(text);
        node.set_character_lengths(text.chars().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
        node
    }

    fn tree(runs: Vec<Node>, configure_root: impl FnOnce(&mut Node)) -> Tree {
        let mut root = Node::new(Role::MultilineTextInput);
        root.set_children(
            (1..=runs.len())
                .map(|i| NodeId(i as u64))
                .collect::<Vec<_>>(),
        );
        configure_root(&mut root);
        let mut nodes = vec![(NodeId(0), root)];
        nodes.extend(
            runs.into_iter()
                .enumerate()
                .map(|(i, run)| (NodeId(i as u64 + 1), run)),
        );
        let update = TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(NodeId(0))),
            tree_id: TreeId::ROOT,
            focus: NodeId(0),
        };
        Tree::new(update, false)
    }

    fn assert_spans(tree: &Tree, expected: (Vec<SpanRange>, usize)) {
        let root = tree.state().root();
        assert_eq!(compute_spans(&root.document_range()), expected);
    }

    #[test]
    fn no_attributes() {
        let tree = tree(vec![text_run("plain")], |_| ());
        assert_spans(&tree, (vec![], 5));
    }

    #[test]
    fn attributes_of_one_run() {
        let tree = tree(
            vec![
                text_run("a "),
                {
                    let mut run = text_run("red");
                    run.set_foreground_color(RED);
                    run.set_italic();
                    run.set_font_weight(700.0);
                    run
                },
                text_run(" b"),
            ],
            |_| (),
        );
        let red = to_android_color(RED);
        assert_eq!(red, 0xffff0000u32 as jint);
        assert_spans(
            &tree,
            (
                vec![
                    SpanRange {
                        span: Span::Style(TYPEFACE_BOLD),
                        start: 2,
                        end: 5,
                    },
                    SpanRange {
                        span: Span::Style(TYPEFACE_ITALIC),
                        start: 2,
                        end: 5,
                    },
                    SpanRange {
                        span: Span::ForegroundColor(red),
                        start: 2,
                        end: 5,
                    },
                ],
                7,
            ),
        );
    }

    #[test]
    fn inherited_attributes_are_merged_across_runs() {
        let tree = tree(
            vec![
                text_run("one "),
                {
                    let mut run = text_run("two ");
                    run.set_underline(TextDecoration {
                        style: TextDecorationStyle::Solid,
                        color: RED,
                    });
                    run
                },
                text_run("three"),
            ],
            |root| {
                root.set_language("fr");
                root.set_font_size(16.4);
            },
        );
        assert_spans(
            &tree,
            (
                vec![
                    SpanRange {
                        span: Span::AbsoluteSize(16),
                        start: 0,
                        end: 13,
                    },
                    SpanRange {
                        span: Span::Locale("fr".into()),
                        start: 0,
                        end: 13,
                    },
                    SpanRange {
                        span: Span::Underline,
                        start: 4,
                        end: 8,
                    },
                ],
                13,
            ),
        );
    }

    #[test]
    fn same_attribute_in_separate_runs() {
        let italic = || {
            let mut run = text_run("x");
            run.set_italic();
            run
        };
        let tree = tree(vec![italic(), text_run("y"), italic()], |_| ());
        assert_spans(
            &tree,
            (
                vec![
                    SpanRange {
                        span: Span::Style(TYPEFACE_ITALIC),
                        start: 0,
                        end: 1,
                    },
                    SpanRange {
                        span: Span::Style(TYPEFACE_ITALIC),
                        start: 2,
                        end: 3,
                    },
                ],
                3,
            ),
        );
    }

    #[test]
    fn spelling_and_grammar_errors() {
        let tree = tree(
            vec![
                {
                    let mut run = text_run("speling ");
                    run.set_is_spelling_error();
                    run
                },
                {
                    let mut run = text_run("and ");
                    run.set_is_spelling_error();
                    run.set_is_grammar_error();
                    run
                },
                {
                    let mut run = text_run("grammar");
                    run.set_is_grammar_error();
                    run
                },
            ],
            |_| (),
        );
        assert_spans(
            &tree,
            (
                vec![
                    SpanRange {
                        span: Span::Suggestion(SUGGESTION_FLAG_MISSPELLED),
                        start: 0,
                        end: 12,
                    },
                    SpanRange {
                        span: Span::Suggestion(SUGGESTION_FLAG_GRAMMAR_ERROR),
                        start: 8,
                        end: 19,
                    },
                ],
                19,
            ),
        );
    }

    #[test]
    fn offsets_are_in_utf16_code_units() {
        let tree = tree(
            vec![text_run("😀é"), {
                let mut run = text_run("b");
                run.set_italic();
                run
            }],
            |_| (),
        );
        assert_spans(
            &tree,
            (
                vec![SpanRange {
                    span: Span::Style(TYPEFACE_ITALIC),
                    start: 3,
                    end: 4,
                }],
                4,
            ),
        );
    }
}
