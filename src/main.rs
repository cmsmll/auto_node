use auto_node::AutoNode;

#[tokio::main]
async fn main() {
    let path = auto_node::web::data_file_path();
    let an = AutoNode::from_json(&path).unwrap_or_else(|e| {
        eprintln!("Failed to load {}: {e}; starting empty", path.display());
        AutoNode::default()
    });
    auto_node::web::serve(an).await.unwrap();
}
