// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{
    Action, ActionRequest, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate,
};

pub const ROOT_ID: NodeId = NodeId(0);
pub const HEADING_ID: NodeId = NodeId(1);
pub const GROUP_ID: NodeId = NodeId(2);
pub const WIFI_ID: NodeId = NodeId(3);
pub const VOLUME_ID: NodeId = NodeId(4);
pub const SAVE_ID: NodeId = NodeId(5);

pub const SAVE_BOUNDS: Rect = Rect {
    x0: 60.0,
    y0: 120.0,
    x1: 360.0,
    y1: 240.0,
};

pub fn full_update(nodes: Vec<(NodeId, Node)>) -> TreeUpdate {
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(ROOT_ID)),
        tree_id: TreeId::ROOT,
        focus: ROOT_ID,
    }
}

pub fn button(label: &str) -> Node {
    let mut node = Node::new(Role::Button);
    node.set_label(label);
    node.add_action(Action::Click);
    node
}

pub fn settings_tree() -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_children(vec![HEADING_ID, GROUP_ID, SAVE_ID]);

    let mut heading = Node::new(Role::Heading);
    heading.set_label("Settings");
    heading.set_language("fr");

    let mut group = Node::new(Role::Group);
    group.set_label("Options");
    group.set_children(vec![WIFI_ID, VOLUME_ID]);

    let mut wifi = Node::new(Role::CheckBox);
    wifi.set_label("Wi-Fi");
    wifi.set_toggled(Toggled::True);
    wifi.add_action(Action::Click);

    let mut volume = Node::new(Role::Slider);
    volume.set_label("Volume");
    volume.set_numeric_value(50.0);
    volume.add_action(Action::Increment);
    volume.add_action(Action::Decrement);

    let mut save = button("Save");
    save.set_description("Saves your changes");
    save.set_author_id("save-button");
    save.set_bounds(SAVE_BOUNDS);

    full_update(vec![
        (ROOT_ID, root),
        (HEADING_ID, heading),
        (GROUP_ID, group),
        (WIFI_ID, wifi),
        (VOLUME_ID, volume),
        (SAVE_ID, save),
    ])
}

pub fn partial_update(nodes: Vec<(NodeId, Node)>) -> TreeUpdate {
    TreeUpdate {
        nodes,
        tree: None,
        tree_id: TreeId::ROOT,
        focus: ROOT_ID,
    }
}

pub fn request(action: Action, target_node: NodeId) -> ActionRequest {
    ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node,
        data: None,
    }
}
