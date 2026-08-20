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

    /// 从 JSON 文件加载 AutoNode 完整状态（含 start/count/节点）。
    ///
    /// 文件格式为前端数据结构（节点事件字段名为 `events`，见 [`AutoNodeFile`]）。
    /// 文件不存在、读取失败或 JSON 格式非法时返回 [`std::io::Error`]。
    pub fn from_json<P: AsRef<std::path::Path>>(file_path: P) -> Result<Self, std::io::Error> {
        let data = std::fs::read_to_string(file_path)?;
        let file: AutoNodeFile = serde_json::from_str(&data)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let an = AutoNode::default();
        for node in file.nodes {
            an.add_node(Node {
                id: node.id,
                name: node.name,
                event: node.events,
            });
        }
        an.inner.count.store(file.count, Ordering::SeqCst);
        an.inner.start.store(file.start, Ordering::SeqCst);
        Ok(an)
    }

    /// 将 AutoNode 完整状态（含 start/count/节点）以前端数据结构序列化写入 JSON 文件。
    pub fn to_json<P: AsRef<std::path::Path>>(&self, file_path: P) -> Result<(), std::io::Error> {
        let file = AutoNodeFile {
            start: self.inner.start.load(Ordering::SeqCst),
            count: self.inner.count.load(Ordering::SeqCst),
            nodes: self
                .nodes()
                .into_iter()
                .map(|n| NodeFile {
                    id: n.id,
                    name: n.name,
                    events: n.event,
                })
                .collect(),
        };
        let data = serde_json::to_string_pretty(&file)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(file_path, data)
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

/// 持久化文件中的节点结构（前端数据结构：事件字段名为 `events`）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeFile {
    pub id: usize,
    pub name: String,
    pub events: Vec<EventEnum>,
}

/// AutoNode 持久化文件结构（前端数据结构，单文件全量快照）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoNodeFile {
    pub start: usize,
    pub count: usize,
    pub nodes: Vec<NodeFile>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_json_from_json_roundtrip() {
        let an = AutoNode::default();
        let p = Node {
            id: an.next_id(),
            name: "text".to_string(),
            event: vec![crate::event::Print { message: "Hi".into() }.into()],
        };
        let i = Node {
            id: an.next_id(),
            name: "interval".to_string(),
            event: vec![
                crate::event::Interval { interval: 1000, node_id: p.id }.into(),
                crate::event::Goto { node_id: p.id }.into(),
            ],
        };
        an.set_start(i.id);
        an.add_node(p);
        an.add_node(i);

        let path = std::env::temp_dir().join(format!("auto_node_test_{}.json", std::process::id()));
        an.to_json(&path).unwrap();

        let loaded = AutoNode::from_json(&path).unwrap();
        std::fs::remove_file(&path).ok();

        let original = an.nodes();
        let restored = loaded.nodes();
        assert_eq!(original.len(), restored.len());
        for (a, b) in original.iter().zip(&restored) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.name, b.name);
            assert_eq!(a.event.len(), b.event.len());
            assert_eq!(
                serde_json::to_string(&a.event).unwrap(),
                serde_json::to_string(&b.event).unwrap()
            );
        }
        // start/count 恢复：count 继续从保存时的值分配
        assert_eq!(loaded.next_id(), 2);
    }

    #[test]
    fn from_json_missing_file_errors() {
        let err = AutoNode::from_json("no_such_file_xyz.json").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    }

    #[test]
    fn from_json_invalid_json_errors() {
        let path = std::env::temp_dir().join(format!("auto_node_bad_{}.json", std::process::id()));
        std::fs::write(&path, "{ not valid json").unwrap();
        let err = AutoNode::from_json(&path).unwrap_err();
        std::fs::remove_file(&path).ok();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }
}
