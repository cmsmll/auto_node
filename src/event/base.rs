use serde::{Deserialize, Serialize};

use crate::event::{Context, Event};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Print {
    pub message: String,
}

impl Event for Print {
    fn run(&self, _cxt: &Context) {
        println!("{}", self.message);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Interval {
    pub interval: u64,
    pub node_id: usize,
}

impl Event for Interval {
    fn run(&self, ctx: &Context) {
        std::thread::sleep(std::time::Duration::from_millis(self.interval));
        if let Some(node) = ctx.auto_node.get_node(self.node_id) {
            node.run(ctx);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goto {
    pub node_id: usize,
}

impl Event for Goto {
    fn run(&self, ctx: &Context) {
        if let Some(node) = ctx.auto_node.get_node(self.node_id) {
            node.run(ctx);
        }
    }
}
