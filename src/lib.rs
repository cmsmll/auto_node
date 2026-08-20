pub mod event;
pub mod web;

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use parking_lot::Mutex;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

use crate::event::{Context, Event, EventEnum};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AutoNode {
    #[serde(flatten)]
    inner: Arc<AutoNodeInnter>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct AutoNodeInnter {
    start: AtomicUsize,                        // 启动节点
    count: AtomicUsize,                        // 节点计数器
    nodes: Mutex<FxHashMap<usize, Arc<Node>>>, // 节点集合
}

impl AutoNode {
    pub fn run(&self) {
        let start = self.inner.start.load(Ordering::SeqCst);
        if let Some(node) = self.get_node(start) {
            node.run(&Context { auto_node: Arc::new(self.clone()) });
        }
    }

    pub fn next_id(&self) -> usize {
        self.inner.count.fetch_add(1, Ordering::SeqCst)
    }

    pub fn set_start(&self, start: usize) {
        self.inner.start.store(start, Ordering::SeqCst);
    }

    pub fn add_node(&self, node: Node) {
        let node = Arc::new(node);
        self.inner.nodes.lock().insert(node.id, node);
    }

    pub fn get_node(&self, id: usize) -> Option<Arc<Node>> {
        self.inner.nodes.lock().get(&id).cloned()
    }

    /// 返回全部节点的副本（按 id 升序）
    pub fn nodes(&self) -> Vec<Node> {
        let mut nodes: Vec<Node> = self
            .inner
            .nodes
            .lock()
            .values()
            .map(|node| (**node).clone())
            .collect();
        nodes.sort_unstable_by_key(|node| node.id);
        nodes
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: usize,
    pub name: String,
    pub event: Vec<EventEnum>,
}

impl Node {
    pub fn run(&self, cxt: &Context) {
        for item in &self.event {
            item.run(cxt)
        }
    }
}
