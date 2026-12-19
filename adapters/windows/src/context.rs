// Copyright 2023 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{ActionHandler, ActionRequest, Point};
use accesskit_consumer::{FullNodeId, Tree};
use hashbrown::{HashMap, HashSet};
use std::fmt::{Debug, Formatter};
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard, atomic::AtomicBool};
use windows::{Win32::UI::Accessibility::*, core::ComObject};

use crate::{node::PlatformNode, util::*, window_handle::WindowHandle};

pub(crate) trait ActionHandlerNoMut {
    fn do_action(&self, request: ActionRequest);
}

pub(crate) struct ActionHandlerWrapper<H: ActionHandler + Send>(Mutex<H>);

impl<H: 'static + ActionHandler + Send> ActionHandlerWrapper<H> {
    pub(crate) fn new(inner: H) -> Self {
        Self(Mutex::new(inner))
    }
}

impl<H: ActionHandler + Send> ActionHandlerNoMut for ActionHandlerWrapper<H> {
    fn do_action(&self, request: ActionRequest) {
        self.0.lock().unwrap().do_action(request)
    }
}

#[derive(Default)]
struct EventListeners {
    events: HashMap<i32, usize>,
    properties: HashMap<i32, usize>,
}

fn add_listener(counts: &mut HashMap<i32, usize>, id: i32) {
    *counts.entry(id).or_default() += 1;
}

fn remove_listener(counts: &mut HashMap<i32, usize>, id: i32) {
    if let Some(count) = counts.get_mut(&id) {
        *count -= 1;
        if *count == 0 {
            counts.remove(&id);
        }
    }
}

/// The events and properties that UI Automation clients were listening for
/// when this snapshot was taken.
pub(crate) struct ListenedEvents {
    events: HashSet<i32>,
    properties: HashSet<i32>,
}

impl ListenedEvents {
    pub(crate) fn has_property(&self, property_id: UIA_PROPERTY_ID) -> bool {
        self.properties.contains(&property_id.0)
    }

    pub(crate) fn retain(&self, events: &mut Vec<QueuedEvent>) {
        events.retain(|event| match event {
            QueuedEvent::Simple { event_id, .. } => self.events.contains(&event_id.0),
            QueuedEvent::PropertyChanged { property_id, .. } => self.has_property(*property_id),
        });
    }
}

pub(crate) struct Context {
    pub(crate) hwnd: WindowHandle,
    pub(crate) tree: RwLock<Tree>,
    pub(crate) action_handler: Arc<dyn ActionHandlerNoMut + Send + Sync>,
    pub(crate) is_placeholder: AtomicBool,
    platform_nodes: Mutex<HashMap<FullNodeId, ComObject<PlatformNode>>>,
    event_listeners: Mutex<EventListeners>,
}

impl Debug for Context {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("hwnd", &self.hwnd)
            .field("tree", &self.tree)
            .field("action_handler", &"ActionHandler")
            .field("is_placeholder", &self.is_placeholder)
            .finish()
    }
}

impl Context {
    pub(crate) fn new(
        hwnd: WindowHandle,
        tree: Tree,
        action_handler: Arc<dyn ActionHandlerNoMut + Send + Sync>,
        is_placeholder: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            hwnd,
            tree: RwLock::new(tree),
            action_handler,
            is_placeholder: AtomicBool::new(is_placeholder),
            platform_nodes: Mutex::new(HashMap::new()),
            event_listeners: Mutex::new(EventListeners::default()),
        })
    }

    pub(crate) fn read_tree(&self) -> RwLockReadGuard<'_, Tree> {
        self.tree.read().unwrap()
    }

    pub(crate) fn client_top_left(&self) -> Point {
        client_top_left(self.hwnd)
    }

    pub(crate) fn do_action(&self, request: ActionRequest) {
        self.action_handler.do_action(request);
    }

    pub(crate) fn get_or_create_platform_node(
        self: &Arc<Self>,
        id: FullNodeId,
    ) -> ComObject<PlatformNode> {
        let mut platform_nodes = self.platform_nodes.lock().unwrap();
        if let Some(result) = platform_nodes.get(&id) {
            return result.clone();
        }

        let result = PlatformNode::new(self, id);
        platform_nodes.insert(id, result.clone());
        result
    }

    pub(crate) fn remove_platform_node(&self, id: FullNodeId) {
        let mut platform_nodes = self.platform_nodes.lock().unwrap();
        platform_nodes.remove(&id);
    }

    pub(crate) fn add_event_listener(&self, event_id: UIA_EVENT_ID, property_ids: &[i32]) {
        let mut listeners = self.event_listeners.lock().unwrap();
        add_listener(&mut listeners.events, event_id.0);
        for property_id in property_ids {
            add_listener(&mut listeners.properties, *property_id);
        }
    }

    pub(crate) fn remove_event_listener(&self, event_id: UIA_EVENT_ID, property_ids: &[i32]) {
        let mut listeners = self.event_listeners.lock().unwrap();
        remove_listener(&mut listeners.events, event_id.0);
        for property_id in property_ids {
            remove_listener(&mut listeners.properties, *property_id);
        }
    }

    pub(crate) fn listened_events(&self) -> ListenedEvents {
        let listeners = self.event_listeners.lock().unwrap();
        ListenedEvents {
            events: listeners.events.keys().copied().collect(),
            properties: listeners.properties.keys().copied().collect(),
        }
    }
}
