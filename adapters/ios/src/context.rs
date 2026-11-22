// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{ActionHandler, ActionRequest, NodeId, TreeId};
use accesskit_consumer::{FullNodeId, Tree};
use hashbrown::HashMap;
use objc2::rc::{Retained, WeakId};
use objc2_foundation::{MainThreadMarker, NSObject, NSObjectProtocol};
use objc2_ui_kit::UIView;
use std::fmt::Debug;
use std::{cell::RefCell, rc::Rc};

use crate::{node::PlatformNode, text_input::TextInputNode};

pub(crate) trait ActionHandlerNoMut {
    fn do_action(&self, request: ActionRequest);
}

pub(crate) struct ActionHandlerWrapper<H: ActionHandler>(RefCell<H>);

impl<H: 'static + ActionHandler> ActionHandlerWrapper<H> {
    pub(crate) fn new(inner: H) -> Self {
        Self(RefCell::new(inner))
    }
}

impl<H: ActionHandler> ActionHandlerNoMut for ActionHandlerWrapper<H> {
    fn do_action(&self, request: ActionRequest) {
        self.0.borrow_mut().do_action(request)
    }
}

#[derive(Debug)]
pub(crate) struct ActiveTextInput {
    pub(crate) node_id: NodeId,
    pub(crate) tree_id: TreeId,
    pub(crate) view: WeakId<UIView>,
}

/// Shared between the adapter and its contexts, since the application may
/// set it before the tree is initialized.
pub(crate) type ActiveTextInputCell = Rc<RefCell<Option<ActiveTextInput>>>;

pub(crate) struct Context {
    pub(crate) view: WeakId<UIView>,
    pub(crate) tree: RefCell<Tree>,
    pub(crate) action_handler: Rc<dyn ActionHandlerNoMut>,
    platform_nodes: RefCell<HashMap<FullNodeId, Retained<PlatformNode>>>,
    pub(crate) platform_focus: RefCell<Option<FullNodeId>>,
    pub(crate) active_text_input: ActiveTextInputCell,
    pub(crate) mtm: MainThreadMarker,
}

impl Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("view", &self.view)
            .field("tree", &self.tree)
            .field("action_handler", &"ActionHandler")
            .field("platform_nodes", &self.platform_nodes)
            .field("platform_focus", &self.platform_focus)
            .field("active_text_input", &self.active_text_input)
            .field("mtm", &self.mtm)
            .finish()
    }
}

impl Context {
    pub(crate) fn new(
        view: WeakId<UIView>,
        tree: Tree,
        action_handler: Rc<dyn ActionHandlerNoMut>,
        active_text_input: ActiveTextInputCell,
        mtm: MainThreadMarker,
    ) -> Rc<Self> {
        Rc::new(Self {
            view,
            tree: RefCell::new(tree),
            action_handler,
            platform_nodes: RefCell::new(HashMap::new()),
            platform_focus: RefCell::new(None),
            active_text_input,
            mtm,
        })
    }

    /// Replaces the element of a node that started or stopped needing a
    /// [`TextInputNode`].
    pub(crate) fn get_or_create_platform_node(
        self: &Rc<Self>,
        id: FullNodeId,
    ) -> Option<Retained<PlatformNode>> {
        let is_text_input = {
            let tree = self.tree.borrow();
            TextInputNode::is_needed_for(&tree.state().node_by_id(id)?)
        };
        if let Some(result) = self.platform_nodes.borrow().get(&id) {
            let object: &NSObject = PlatformNode::as_ns_object(result);
            if object.is_kind_of::<TextInputNode>() == is_text_input {
                return Some(result.clone());
            }
        }

        let result = if is_text_input {
            Retained::into_super(TextInputNode::new(self, id)?)
        } else {
            PlatformNode::new(self, id)?
        };
        let replaced = self.platform_nodes.borrow_mut().insert(id, result.clone());
        // Its dealloc can call `accessibilityContainer`, which reads the cache.
        // See https://github.com/flutter/flutter/issues/87247.
        drop(replaced);
        Some(result)
    }

    pub(crate) fn remove_platform_node(&self, id: FullNodeId) -> Option<Retained<PlatformNode>> {
        let mut platform_nodes = self.platform_nodes.borrow_mut();
        platform_nodes.remove(&id)
    }

    pub(crate) fn do_action(&self, request: ActionRequest) {
        self.action_handler.do_action(request);
    }
}
