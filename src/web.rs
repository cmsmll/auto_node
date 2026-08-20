//! Web 可视化操作界面：axum 服务 + 静态页面 + 整份 JSON 数据存取 API

use std::{
    net::SocketAddr,
    sync::atomic::{AtomicBool, Ordering},
};

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use tower_http::services::{ServeDir, ServeFile};

use crate::{AutoNode, AutoNodeFile};

/// 运行状态标志：防止重复触发执行器
static RUNNING: AtomicBool = AtomicBool::new(false);

/// 数据文件路径：`AUTO_NODE_DATA_DIR` 目录下的 nodes.json，默认 `static/nodes.json`
pub fn data_file_path() -> std::path::PathBuf {
    match std::env::var("AUTO_NODE_DATA_DIR") {
        Ok(dir) => std::path::PathBuf::from(dir).join("nodes.json"),
        Err(_) => std::path::PathBuf::from("static/nodes.json"),
    }
}

/// 将 AutoNode 全量快照写入数据文件（自动创建父目录）
fn persist(an: &AutoNode) -> Result<(), std::io::Error> {
    let path = data_file_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    an.to_json(path)
}

/// GET /api/data：返回整份 AutoNode 数据（前端数据结构 {start, nodes}）
async fn get_data(State(an): State<AutoNode>) -> Json<AutoNodeFile> {
    Json(an.to_file())
}

/// POST /api/data：接收整份 AutoNode 数据，清空重建状态并落盘
async fn set_data(
    State(an): State<AutoNode>,
    Json(file): Json<AutoNodeFile>,
) -> Result<Json<AutoNodeFile>, StatusCode> {
    an.clear();
    for node in file.nodes {
        an.add_node(crate::Node {
            id: node.id,
            name: node.name,
            event: node.events,
        });
    }
    an.set_start(file.start);
    persist(&an).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(an.to_file()))
}

/// POST /api/run：触发 AutoNode 执行器，在独立线程运行 `an.run()`。
/// 已在运行（含节点图无限循环）时返回 409。
async fn run(State(an): State<AutoNode>) -> Result<StatusCode, StatusCode> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err(StatusCode::CONFLICT);
    }
    std::thread::spawn(move || {
        an.run();
        RUNNING.store(false, Ordering::SeqCst);
    });
    Ok(StatusCode::ACCEPTED)
}

/// 启动 Web 服务。端口取环境变量 `AUTO_NODE_PORT`，默认 8080。
///
/// 启动时若数据文件存在，则从文件加载 AutoNode 状态；否则使用传入的 `an`。
pub async fn serve(an: AutoNode) -> Result<(), std::io::Error> {
    let port = std::env::var("AUTO_NODE_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8080);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    let path = data_file_path();
    let an = match AutoNode::from_json(&path) {
        Ok(loaded) => {
            println!("Loaded AutoNode data from {}", path.display());
            loaded
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => an,
        Err(e) => {
            eprintln!("Failed to load {}: {e}; starting with given state", path.display());
            an
        }
    };

    let app = Router::new()
        .route("/api/data", get(get_data).post(set_data))
        .route("/api/run", post(run))
        .fallback_service(
            ServeDir::new("static").not_found_service(ServeFile::new("static/index.html")),
        )
        .with_state(an);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("AutoNode web UI: http://{addr}");
    axum::serve(listener, app).await.map_err(std::io::Error::other)
}
