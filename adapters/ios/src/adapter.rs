// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from the Flutter engine.
// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node, NodeId, Role,
    TreeId, TreeInfo, TreeUpdate,
};
use accesskit_consumer::{FilterResult, Tree};
use objc2::{
    ClassType, DeclaredClass, declare_class, msg_send_id,
    mutability::MainThreadOnly,
    rc::{Retained, WeakId},
    runtime::AnyObject,
    sel,
};
use objc2_foundation::{
    CGPoint, MainThreadMarker, NSArray, NSAttributedString, NSNotification, NSNotificationCenter,
    NSNotificationName, NSObject,
};
use objc2_ui_kit::{
    UIAccessibilityBoldTextStatusDidChangeNotification,
    UIAccessibilityDarkerSystemColorsStatusDidChangeNotification,
    UIAccessibilityInvertColorsStatusDidChangeNotification, UIAccessibilityIsSpeakScreenEnabled,
    UIAccessibilityIsSwitchControlRunning, UIAccessibilityIsVoiceOverRunning,
    UIAccessibilityOnOffSwitchLabelsDidChangeNotification,
    UIAccessibilityReduceMotionStatusDidChangeNotification,
    UIAccessibilitySpeakScreenStatusDidChangeNotification,
    UIAccessibilitySwitchControlStatusDidChangeNotification,
    UIAccessibilityVideoAutoplayStatusDidChangeNotification,
    UIAccessibilityVoiceOverStatusDidChangeNotification, UIView,
};
use std::cell::RefCell;
use std::fmt::{Debug, Formatter};
use std::rc::{Rc, Weak};
use std::{ffi::c_void, ptr::null_mut};

use crate::{
    attributed_text::attributed_value,
    context::{
        ActionHandlerNoMut, ActionHandlerWrapper, ActiveTextInput, ActiveTextInputCell, Context,
    },
    event::{EventGenerator, QueuedEvents, layout_event, screen_changed_event},
    filters::{element_at_point, filter},
    node::PlatformNode,
    text::TextTokenizer,
    util::from_view_point,
};

const PLACEHOLDER_ROOT_ID: NodeId = NodeId(0);

enum State {
    Inactive {
        view: WeakId<UIView>,
        action_handler: Rc<dyn ActionHandlerNoMut>,
        active_text_input: ActiveTextInputCell,
        mtm: MainThreadMarker,
    },
    Placeholder {
        placeholder_context: Rc<Context>,
        action_handler: Rc<dyn ActionHandlerNoMut>,
    },
    Active(Rc<Context>),
}

impl Debug for State {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            State::Inactive {
                view,
                action_handler: _,
                active_text_input: _,
                mtm,
            } => f
                .debug_struct("Inactive")
                .field("view", view)
                .field("mtm", mtm)
                .finish(),
            State::Placeholder {
                placeholder_context,
                action_handler: _,
            } => f
                .debug_struct("Placeholder")
                .field("placeholder_context", placeholder_context)
                .finish(),
            State::Active(context) => f.debug_struct("Active").field("context", context).finish(),
        }
    }
}

struct PlaceholderActionHandler;

impl ActionHandler for PlaceholderActionHandler {
    fn do_action(&mut self, _request: ActionRequest) {}
}

fn any_assistive_tech_running() -> bool {
    unsafe {
        UIAccessibilityIsVoiceOverRunning().as_bool()
            || UIAccessibilityIsSwitchControlRunning().as_bool()
            || UIAccessibilityIsSpeakScreenEnabled().as_bool()
    }
}

fn observed_notification_names() -> [&'static NSNotificationName; 9] {
    unsafe {
        [
            UIAccessibilityVoiceOverStatusDidChangeNotification,
            UIAccessibilitySwitchControlStatusDidChangeNotification,
            UIAccessibilitySpeakScreenStatusDidChangeNotification,
            UIAccessibilityInvertColorsStatusDidChangeNotification,
            UIAccessibilityReduceMotionStatusDidChangeNotification,
            UIAccessibilityBoldTextStatusDidChangeNotification,
            UIAccessibilityDarkerSystemColorsStatusDidChangeNotification,
            UIAccessibilityOnOffSwitchLabelsDidChangeNotification,
            UIAccessibilityVideoAutoplayStatusDidChangeNotification,
        ]
    }
}

type ActivationHandlerCell = RefCell<Box<dyn ActivationHandler>>;
type DeactivationHandlerCell = RefCell<Box<dyn DeactivationHandler>>;

/// Ensure `state` is `Active` or `Placeholder`. If currently `Inactive`,
/// call the activation handler outside the state borrow and commit the
/// resulting transition on re-borrow. If a re-entrant path moved us out
/// of `Inactive` while the handler was running, the existing state wins.
fn get_or_init_context(
    state: &RefCell<State>,
    activation_handler: &ActivationHandlerCell,
) -> Rc<Context> {
    let (view, action_handler, active_text_input, mtm) = {
        let state = state.borrow();
        match &*state {
            State::Active(context) => return Rc::clone(context),
            State::Placeholder {
                placeholder_context,
                ..
            } => return Rc::clone(placeholder_context),
            State::Inactive {
                view,
                action_handler,
                active_text_input,
                mtm,
            } => (
                view.clone(),
                Rc::clone(action_handler),
                Rc::clone(active_text_input),
                *mtm,
            ),
        }
    };

    let initial = activation_handler.borrow_mut().request_initial_tree();

    let mut state = state.borrow_mut();
    match &*state {
        State::Active(context) => Rc::clone(context),
        State::Placeholder {
            placeholder_context,
            ..
        } => Rc::clone(placeholder_context),
        State::Inactive { .. } => match initial {
            Some(initial_state) => {
                let tree = Tree::new(initial_state, true);
                let context = Context::new(view, tree, action_handler, active_text_input, mtm);
                let result = Rc::clone(&context);
                *state = State::Active(context);
                result
            }
            None => {
                let placeholder_update = TreeUpdate {
                    nodes: vec![(PLACEHOLDER_ROOT_ID, Node::new(Role::Window))],
                    tree: Some(TreeInfo::new(PLACEHOLDER_ROOT_ID)),
                    tree_id: TreeId::ROOT,
                    focus: PLACEHOLDER_ROOT_ID,
                };
                let placeholder_tree = Tree::new(placeholder_update, true);
                let placeholder_context = Context::new(
                    view,
                    placeholder_tree,
                    Rc::new(ActionHandlerWrapper::new(PlaceholderActionHandler {})),
                    active_text_input,
                    mtm,
                );
                let result = Rc::clone(&placeholder_context);
                *state = State::Placeholder {
                    placeholder_context,
                    action_handler,
                };
                result
            }
        },
    }
}

fn try_activate(
    state: &RefCell<State>,
    activation_handler: &ActivationHandlerCell,
) -> Option<QueuedEvents> {
    if !any_assistive_tech_running() {
        return None;
    }
    if !matches!(&*state.borrow(), State::Inactive { .. }) {
        return None;
    }
    let context = get_or_init_context(state, activation_handler);
    if !matches!(&*state.borrow(), State::Active(_)) {
        return None;
    }
    let focus_id = context.tree.borrow().state().focus().map(|node| node.id());
    focus_id.map(|id| QueuedEvents::new(context, vec![layout_event(Some(id))]))
}

fn try_deactivate(state: &RefCell<State>, deactivation_handler: &DeactivationHandlerCell) {
    let transitioned = {
        let mut state = state.borrow_mut();
        let (context, action_handler) = match &*state {
            State::Inactive { .. } => return,
            State::Placeholder {
                placeholder_context,
                action_handler,
            } => (placeholder_context, Rc::clone(action_handler)),
            State::Active(context) => (context, Rc::clone(&context.action_handler)),
        };
        *state = State::Inactive {
            view: context.view.clone(),
            action_handler,
            active_text_input: Rc::clone(&context.active_text_input),
            mtm: context.mtm,
        };
        true
    };
    if transitioned {
        deactivation_handler.borrow_mut().deactivate_accessibility();
    }
}

struct StatusObserverIvars {
    state: Weak<RefCell<State>>,
    activation_handler: Weak<ActivationHandlerCell>,
    deactivation_handler: Weak<DeactivationHandlerCell>,
}

declare_class!(
    struct StatusObserver;

    unsafe impl ClassType for StatusObserver {
        type Super = NSObject;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitAccessibilityStatusObserver";
    }

    impl DeclaredClass for StatusObserver {
        type Ivars = StatusObserverIvars;
    }

    unsafe impl StatusObserver {
        #[method(accessibilityStatusChanged:)]
        fn accessibility_status_changed(&self, _notification: &NSNotification) {
            let ivars = self.ivars();
            if any_assistive_tech_running() {
                if let (Some(state), Some(activation_handler)) =
                    (ivars.state.upgrade(), ivars.activation_handler.upgrade())
                {
                    let _ = get_or_init_context(&state, &activation_handler);
                }
            } else if let (Some(state), Some(deactivation_handler)) =
                (ivars.state.upgrade(), ivars.deactivation_handler.upgrade())
            {
                try_deactivate(&state, &deactivation_handler);
            }
        }
    }
);

impl StatusObserver {
    fn new(
        state: Weak<RefCell<State>>,
        activation_handler: Weak<ActivationHandlerCell>,
        deactivation_handler: Weak<DeactivationHandlerCell>,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(StatusObserverIvars {
            state,
            activation_handler,
            deactivation_handler,
        });
        unsafe { msg_send_id![super(this), init] }
    }
}

/// An AccessKit adapter for an owned `UIView`.
///
/// The adapter bridges an AccessKit tree to UIKit's informal accessibility
/// container protocol. Because UIKit dispatches accessibility queries directly
/// to the view, the caller must own a `UIView` subclass and forward the
/// relevant messages to the adapter. The view must be retained for at least
/// as long as the adapter.
///
/// A typical setup looks like this:
///
/// 1. In the view's initializer, create an `Adapter` with
///    [`Adapter::new`], passing a pointer to the view and the required
///    handlers. Store the adapter alongside the view (e.g. in an
///    associated object or a Rust-side wrapper).
/// 2. Override `isAccessibilityElement` to return the result of
///    [`Adapter::is_accessibility_element`].
/// 3. Override `accessibilityElements` to return the result of
///    [`Adapter::accessibility_elements`].
/// 4. Override `accessibilityHitTest:withEvent:` to return the result of
///    [`Adapter::hit_test`].
/// 5. In `viewDidAppear:`, call [`Adapter::view_did_appear`] and raise
///    the returned events.
/// 6. Whenever the application's accessibility tree changes, call
///    [`Adapter::update_if_active`] and raise the returned events.
///
/// All adapter methods must be called on the main thread.
pub struct Adapter {
    state: Rc<RefCell<State>>,
    active_text_input: ActiveTextInputCell,
    activation_handler: Rc<ActivationHandlerCell>,
    #[allow(dead_code)]
    deactivation_handler: Rc<DeactivationHandlerCell>,
    status_observer: Retained<StatusObserver>,
}

impl Debug for Adapter {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Adapter")
            .field("state", &self.state)
            .finish()
    }
}

impl Adapter {
    /// Create a new iOS adapter. This function must be called on
    /// the main thread.
    ///
    /// All handlers will always be called on the main thread.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView`.
    pub unsafe fn new(
        view: *mut c_void,
        activation_handler: impl 'static + ActivationHandler,
        action_handler: impl 'static + ActionHandler,
        deactivation_handler: impl 'static + DeactivationHandler,
    ) -> Self {
        let view = unsafe { Retained::retain(view as *mut UIView) }.unwrap();
        let view = WeakId::from_retained(&view);
        let mtm = MainThreadMarker::new().unwrap();

        let active_text_input = ActiveTextInputCell::default();
        let state = Rc::new(RefCell::new(State::Inactive {
            view,
            action_handler: Rc::new(ActionHandlerWrapper::new(action_handler)),
            active_text_input: Rc::clone(&active_text_input),
            mtm,
        }));
        let activation_handler: Rc<ActivationHandlerCell> =
            Rc::new(RefCell::new(Box::new(activation_handler)));
        let deactivation_handler: Rc<DeactivationHandlerCell> =
            Rc::new(RefCell::new(Box::new(deactivation_handler)));

        let status_observer = StatusObserver::new(
            Rc::downgrade(&state),
            Rc::downgrade(&activation_handler),
            Rc::downgrade(&deactivation_handler),
            mtm,
        );
        let center = unsafe { NSNotificationCenter::defaultCenter() };
        for name in observed_notification_names() {
            unsafe {
                center.addObserver_selector_name_object(
                    status_observer.as_ref().as_ref(),
                    sel!(accessibilityStatusChanged:),
                    Some(name),
                    None,
                );
            }
        }

        Self {
            state,
            active_text_input,
            activation_handler,
            deactivation_handler,
            status_observer,
        }
    }

    /// If and only if the tree has been initialized, call the provided function
    /// and apply the resulting update. Note: If the caller's implementation of
    /// [`ActivationHandler::request_initial_tree`] initially returned `None`,
    /// the [`TreeUpdate`] returned by the provided function must contain
    /// a full tree.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it.
    pub fn update_if_active(
        &self,
        update_factory: impl FnOnce() -> TreeUpdate,
    ) -> Option<QueuedEvents> {
        if matches!(&*self.state.borrow(), State::Inactive { .. }) {
            return None;
        }
        let update = update_factory();
        let mut state = self.state.borrow_mut();
        match &mut *state {
            State::Inactive { .. } => None,
            State::Placeholder {
                placeholder_context,
                action_handler,
            } => {
                let tree = Tree::new(update, true);
                let context = Context::new(
                    placeholder_context.view.clone(),
                    tree,
                    Rc::clone(action_handler),
                    Rc::clone(&placeholder_context.active_text_input),
                    placeholder_context.mtm,
                );
                let focus_id = context.tree.borrow().state().focus().map(|node| node.id());
                let queued_events = focus_id.map(|id| {
                    let events = vec![screen_changed_event(Some(id))];
                    QueuedEvents::new(Rc::clone(&context), events)
                });
                *state = State::Active(context);
                queued_events
            }
            State::Active(context) => {
                let mut event_generator = EventGenerator::new(context.clone());
                {
                    let mut tree = context.tree.borrow_mut();
                    tree.update_and_process_changes(update, &mut event_generator);
                }
                Some(event_generator.into_result())
            }
        }
    }

    /// Called when the host view has just appeared on screen. If an assistive
    /// technology is running, this proactively builds the accessibility tree.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it.
    pub fn view_did_appear(&self) -> Option<QueuedEvents> {
        try_activate(&self.state, &self.activation_handler)
    }

    /// Tell the adapter that `view`, which has just become the first
    /// responder, is editing the given text input node, so that assistive
    /// technologies follow the text while it's edited. Call
    /// [`Adapter::clear_text_input_view`] once editing stops.
    ///
    /// The view should be a subview of the adapter's view, with a non-zero
    /// size, and its `UITextInput` implementation must use [`TextPosition`]
    /// and [`TextRange`](crate::TextRange). The adapter only keeps a weak
    /// reference to it.
    ///
    /// While it edits a password, assistive technologies read the view's
    /// `accessibilityValue`, which must then mask each UTF-16 code unit of
    /// the text.
    ///
    /// [`TextPosition`]: crate::TextPosition
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView` that
    /// conforms to `UITextInput`.
    pub unsafe fn set_text_input_view(&self, view: *mut c_void, node_id: NodeId, tree_id: TreeId) {
        let view = unsafe { Retained::retain(view as *mut UIView) }.unwrap();
        *self.active_text_input.borrow_mut() = Some(ActiveTextInput {
            node_id,
            tree_id,
            view: WeakId::from_retained(&view),
        });
    }

    /// Tell the adapter that the view passed to
    /// [`Adapter::set_text_input_view`] stopped editing.
    pub fn clear_text_input_view(&self) {
        *self.active_text_input.borrow_mut() = None;
    }

    /// The text to return from the `accessibilityAttributedValue` property of
    /// the view passed to [`Adapter::set_text_input_view`], so that assistive
    /// technologies report attributes such as bold. Return `nil` instead if
    /// the view's text is newer than the last tree update.
    pub fn edited_attributed_text(&self) -> Option<Retained<NSAttributedString>> {
        let state = self.state.borrow();
        let State::Active(context) = &*state else {
            return None;
        };
        let active = context.active_text_input.borrow();
        let active = active.as_ref()?;
        let tree = context.tree.borrow();
        let node = tree
            .state()
            .node_by_tree_local_id(active.node_id, active.tree_id)?;
        attributed_value(&node)
    }

    /// A tokenizer to return from the `tokenizer` property of `view`, the
    /// view passed to [`Adapter::set_text_input_view`].
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView` that
    /// conforms to `UITextInput`.
    pub unsafe fn text_tokenizer(&self, view: *mut c_void) -> Retained<TextTokenizer> {
        let view = unsafe { Retained::retain(view as *mut UIView) }.unwrap();
        let state = Rc::downgrade(&self.state);
        let weak_view = WeakId::from_retained(&view);
        let node = move || {
            let state = state.upgrade()?;
            let State::Active(context) = &*state.borrow() else {
                return None;
            };
            let view = weak_view.load()?;
            let id = {
                let active = context.active_text_input.borrow();
                let active = active.as_ref()?;
                if active.view.load()? != view {
                    return None;
                }
                let tree = context.tree.borrow();
                let node = tree
                    .state()
                    .node_by_tree_local_id(active.node_id, active.tree_id)?;
                node.id()
            };
            Some((Rc::clone(context), id))
        };
        TextTokenizer::new(&view, Box::new(node))
    }

    /// Move the accessibility focus from the view passed to
    /// [`Adapter::set_text_input_view`] to the text input node it is
    /// editing. Call this from the view's
    /// `accessibilityElementDidBecomeFocused` when its
    /// `accessibilityElementIsFocused` returns `YES`.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it.
    pub fn redirect_accessibility_focus(&self) -> Option<QueuedEvents> {
        let (node_id, tree_id) = {
            let active = self.active_text_input.borrow();
            let active = active.as_ref()?;
            (active.node_id, active.tree_id)
        };
        let context = match &*self.state.borrow() {
            State::Active(context) => Rc::clone(context),
            _ => return None,
        };
        let id = context
            .tree
            .borrow()
            .state()
            .node_by_tree_local_id(node_id, tree_id)?
            .id();
        // Posting the notification anyway would make VoiceOver start over,
        // with a sound or a vibration and sometimes no announcement.
        if *context.platform_focus.borrow() == Some(id) {
            return None;
        }
        Some(QueuedEvents::new(
            context,
            vec![screen_changed_event(Some(id))],
        ))
    }

    // UIAccessibilityContainer methods

    /// Indicates whether the view itself is an accessibility element.
    /// This corresponds to `isAccessibilityElement`.
    pub fn is_accessibility_element(&self) -> bool {
        let _ = get_or_init_context(&self.state, &self.activation_handler);
        false
    }

    /// Returns all accessibility elements in the container.
    /// This corresponds to `accessibilityElements`.
    pub fn accessibility_elements(&self) -> *mut NSArray<NSObject> {
        let context = get_or_init_context(&self.state, &self.activation_handler);
        let tree = context.tree.borrow();
        let state = tree.state();
        let node = state.root();

        let platform_nodes = if filter(&node) == FilterResult::Include {
            context
                .get_or_create_platform_node(node.id())
                .map(PlatformNode::into_ns_object)
                .into_iter()
                .collect::<Vec<Retained<NSObject>>>()
        } else {
            node.filtered_children(filter)
                .filter_map(|node| context.get_or_create_platform_node(node.id()))
                .map(PlatformNode::into_ns_object)
                .collect::<Vec<Retained<NSObject>>>()
        };

        let array = NSArray::from_vec(platform_nodes);
        Retained::autorelease_return(array)
    }

    // UIAccessibilityHitTest methods

    /// Returns the accessibility element at the specified point, which is in
    /// the coordinate space of the view.
    /// This corresponds to `accessibilityHitTest:withEvent:`.
    pub fn hit_test(&self, point: CGPoint) -> *mut NSObject {
        let context = get_or_init_context(&self.state, &self.activation_handler);
        let view = match context.view.load() {
            Some(view) => view,
            None => return null_mut(),
        };
        let tree = context.tree.borrow();
        let tree_state = tree.state();
        let root = tree_state.root();
        let point = from_view_point(&view, &root, point);
        let Some(node) = element_at_point(root, point) else {
            return null_mut();
        };
        match context.get_or_create_platform_node(node.id()) {
            Some(platform_node) => Retained::autorelease_return(platform_node) as *mut _,
            None => null_mut(),
        }
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        let center = unsafe { NSNotificationCenter::defaultCenter() };
        unsafe {
            let observer: &AnyObject = self.status_observer.as_ref().as_ref();
            center.removeObserver(observer);
        }
    }
}
