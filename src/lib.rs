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
    start: AtomicUsize,                        // 启动节点（usize::MAX 表示未设置）
    nodes: Mutex<FxHashMap<usize, Arc<Node>>>, // 节点集合
}

/// 未设置启动节点的哨兵值
const NO_START: usize = usize::MAX;

impl AutoNode {
    pub fn run(&self) {
        let start = self.inner.start.load(Ordering::SeqCst);
        if let Some(node) = self.get_node(start) {
            node.run(&Context { auto_node: Arc::new(self.clone()) });
        }
    }

    /// 生成下一个节点 id：当前节点集合最大 id + 1（空集合时为 0）
    pub fn next_id(&self) -> usize {
        self.inner
            .nodes
            .lock()
            .keys()
            .max()
            .map_or(0, |max| max + 1)
    }

    /// 设置启动节点。`None` 表示清除启动节点（`run()` 不执行任何节点）。
    pub fn set_start(&self, start: Option<usize>) {
        self.inner.start.store(start.unwrap_or(NO_START), Ordering::SeqCst);
    }

    /// 当前启动节点 id；未设置时返回 `None`
    pub fn start(&self) -> Option<usize> {
        let start = self.inner.start.load(Ordering::SeqCst);
        (start != NO_START).then_some(start)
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
        an.set_start(file.start);
        Ok(an)
    }

    /// 将 AutoNode 完整状态（含 start/节点）以前端数据结构序列化写入 JSON 文件。
    pub fn to_json<P: AsRef<std::path::Path>>(&self, file_path: P) -> Result<(), std::io::Error> {
        let file = AutoNodeFile {
            start: self.start(),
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
    pub start: Option<usize>,
    pub nodes: Vec<NodeFile>,
}

