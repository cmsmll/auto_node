use auto_node::{
    AutoNode, Node,
    event::{Goto, Interval, Print},
};

#[tokio::main]
async fn main() {
    let an = AutoNode::default();
    let p = Node {
        id: an.next_id(),
        name: "text".to_string(),
        event: vec![Print { message: "Hello, World!".to_string() }.into()],
    };
    let i = Node {
        id: an.next_id(),
        name: "interval".to_string(),
        event: vec![
            Interval { interval: 1000, node_id: p.id }.into(),
            Goto { node_id: 1 }.into(),
        ],
    };

    an.set_start(i.id);
    an.add_node(p);
    an.add_node(i);
    println!("{}", serde_json::to_string_pretty(&an).unwrap());

    auto_node::web::serve(an).await.unwrap();
}
