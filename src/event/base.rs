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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shell {
    pub command: String,
    pub args: Vec<String>,
}

impl Event for Shell {
    fn run(&self, _ctx: &Context) {
        println!("Running command: {} {:?}", self.command, self.args);
        match std::process::Command::new(&self.command).args(&self.args).output() {
            Ok(output) => {
                if !output.stdout.is_empty() {
                    println!("Command output: {}", String::from_utf8_lossy(&output.stdout));
                }
                if !output.stderr.is_empty() {
                    eprintln!("Command stderr: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            Err(e) => eprintln!("Failed to run command `{}`: {e}", self.command),
        }
    }
}
