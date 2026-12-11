// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use std::{
    cell::{Cell, OnceCell, RefCell},
    ffi::c_void,
    rc::Rc,
};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, TreeUpdate};
use accesskit_ios::Adapter;
use objc2::mutability::MainThreadOnly;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{ClassType, DeclaredClass, class, declare_class, msg_send_id};
use objc2_foundation::{CGPoint, CGRect, CGSize, MainThreadMarker, NSArray, NSObject};
use objc2_ui_kit::{UIResponder, UIView, UIWindow};

#[derive(Default)]
pub struct HandlerEvents {
    pub tree_requested: Cell<bool>,
    pub dropped: Cell<bool>,
}

pub struct NoTree(pub Rc<HandlerEvents>);

impl ActivationHandler for NoTree {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.tree_requested.set(true);
        None
    }
}

impl Drop for NoTree {
    fn drop(&mut self) {
        self.0.dropped.set(true);
    }
}

pub struct InitialTree(pub Option<TreeUpdate>);

impl ActivationHandler for InitialTree {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.take()
    }
}

pub struct NoActions;

impl ActionHandler for NoActions {
    fn do_action(&mut self, _request: ActionRequest) {}
}

pub struct RecordedActions(pub Rc<RefCell<Vec<ActionRequest>>>);

impl ActionHandler for RecordedActions {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.borrow_mut().push(request);
    }
}

pub struct NoDeactivation;

impl DeactivationHandler for NoDeactivation {
    fn deactivate_accessibility(&mut self) {}
}

pub fn new_view() -> Retained<UIView> {
    unsafe { msg_send_id![class!(UIView), new] }
}

// KVO overrides the `class` method to hide its own subclass.
pub fn class_name(object: &NSObject) -> String {
    let object: &AnyObject = object;
    object.class().name().to_owned()
}

pub fn mtm() -> MainThreadMarker {
    MainThreadMarker::new().unwrap()
}

/// Screen coordinates are then those of the view, scaled.
pub fn in_window(view: &UIView) -> Retained<UIWindow> {
    let window = unsafe { UIWindow::initWithFrame(mtm().alloc(), view_frame()) };
    unsafe { window.addSubview(view) };
    window
}

fn view_frame() -> CGRect {
    CGRect::new(CGPoint::ZERO, CGSize::new(400.0, 400.0))
}

declare_class!(
    pub struct AdapterView;

    unsafe impl ClassType for AdapterView {
        #[inherits(UIResponder, NSObject)]
        type Super = UIView;
        type Mutability = MainThreadOnly;
        const NAME: &'static str = "AccessKitTestAdapterView";
    }

    impl DeclaredClass for AdapterView {
        type Ivars = OnceCell<Adapter>;
    }

    unsafe impl AdapterView {
        #[method(isAccessibilityElement)]
        fn is_accessibility_element(&self) -> bool {
            self.adapter().is_accessibility_element()
        }

        #[method(accessibilityElements)]
        fn accessibility_elements(&self) -> *mut NSArray<NSObject> {
            self.adapter().accessibility_elements()
        }

        #[method(accessibilityHitTest:withEvent:)]
        fn accessibility_hit_test(&self, point: CGPoint, _event: *mut AnyObject) -> *mut NSObject {
            self.adapter().hit_test(point)
        }
    }
);

impl AdapterView {
    pub fn new(
        activation_handler: impl 'static + ActivationHandler,
        action_handler: impl 'static + ActionHandler,
    ) -> Retained<Self> {
        let this = mtm().alloc::<Self>().set_ivars(OnceCell::new());
        let view: Retained<Self> =
            unsafe { msg_send_id![super(this), initWithFrame: view_frame()] };
        let adapter = unsafe {
            Adapter::new(
                Retained::as_ptr(&view) as *mut c_void,
                activation_handler,
                action_handler,
                NoDeactivation,
            )
        };
        let _ = view.ivars().set(adapter);
        view
    }

    pub fn adapter(&self) -> &Adapter {
        self.ivars().get().unwrap()
    }
}

pub fn host(initial_tree: TreeUpdate) -> (Retained<AdapterView>, Rc<RefCell<Vec<ActionRequest>>>) {
    let actions = Rc::default();
    let view = AdapterView::new(
        InitialTree(Some(initial_tree)),
        RecordedActions(Rc::clone(&actions)),
    );
    (view, actions)
}
