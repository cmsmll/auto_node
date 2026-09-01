pub mod base;
pub mod node;

use std::sync::Arc;

pub use base::*;

use enum_dispatch::enum_dispatch;
use serde::{Deserialize, Serialize};

use crate::AutoNode;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[enum_dispatch(Event)]
pub enum EventEnum {
    Goto(base::Goto),
    Print(base::Print),
    Interval(base::Interval),
    Shell(base::Shell),
}

#[enum_dispatch]
pub trait Event {
    fn run(&self, _cxt: &Context);
}

pub struct Context {
    pub auto_node: Arc<AutoNode>,
}
