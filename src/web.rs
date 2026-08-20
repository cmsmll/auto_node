//! Web 可视化操作界面：axum 服务 + 静态页面 + 节点/事件 REST API

use std::{
    net::SocketAddr,
    sync::atomic::{AtomicBool, Ordering},
};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tower_http::services::{ServeDir, ServeFile};

use crate::{AutoNode, Node, event::EventEnum};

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

/// 节点摘要（列表用，不含事件配置）
#[derive(Debug, Clone, Serialize)]
pub struct NodeSummary {
    pub id: usize,
    pub name: String,
}

/// 节点详情（含事件配置）
#[derive(Debug, Clone, Serialize)]
pub struct NodeDetail {
    pub id: usize,
    pub name: String,
    pub events: Vec<EventEnum>,
}

#[derive(Debug, Deserialize)]
pub struct NewNodeRequest {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateNodeRequest {
    pub name: String,
    pub events: Vec<EventEnum>,
}

fn to_detail(node: &Node) -> NodeDetail {
    NodeDetail {
        id: node.id,
        name: node.name.clone(),
        events: node.event.clone(),
    }
}

async fn list_nodes(State(an): State<AutoNode>) -> Json<Vec<NodeSummary>> {
    let nodes = an
        .nodes()
        .into_iter()
        .map(|n| NodeSummary {
            id: n.id,
            name: n.name,
        })
        .collect();
    Json(nodes)
}

async fn create_node(
    State(an): State<AutoNode>,
    Json(req): Json<NewNodeRequest>,
) -> Result<(StatusCode, Json<NodeDetail>), StatusCode> {
    let node = Node {
        id: an.next_id(),
        name: req.name,
        event: Vec::new(),
    };
    let detail = to_detail(&node);
    an.add_node(node);
    persist(&an).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((StatusCode::CREATED, Json(detail)))
}

async fn get_node(
    State(an): State<AutoNode>,
    Path(id): Path<usize>,
) -> Result<Json<NodeDetail>, StatusCode> {
    an.get_node(id).map(|n| Json(to_detail(&n))).ok_or(StatusCode::NOT_FOUND)
}

async fn update_node(
    State(an): State<AutoNode>,
    Path(id): Path<usize>,
    Json(req): Json<UpdateNodeRequest>,
) -> Result<Json<NodeDetail>, StatusCode> {
    let node = Node {
        id,
        name: req.name,
        event: req.events,
    };
    let detail = to_detail(&node);
    an.add_node(node);
    persist(&an).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(detail))
}

/// 触发 AutoNode 执行器：在独立线程运行 `an.run()`。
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

#[derive(Debug, Serialize)]
pub struct StartResponse {
    pub start: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct StartRequest {
    pub start: Option<usize>,
}

async fn get_start(State(an): State<AutoNode>) -> Json<StartResponse> {
    Json(StartResponse { start: an.start() })
}

async fn set_start(
    State(an): State<AutoNode>,
    Json(req): Json<StartRequest>,
) -> Result<Json<StartResponse>, StatusCode> {
    an.set_start(req.start);
    persist(&an).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(StartResponse { start: an.start() }))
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
        .route("/api/nodes", get(list_nodes).post(create_node))
        .route("/api/nodes/{id}", get(get_node).put(update_node))
        .route("/api/run", post(run))
        .route("/api/start", get(get_start).post(set_start))
        .fallback_service(
            ServeDir::new("static").not_found_service(ServeFile::new("static/index.html")),
        )
        .with_state(an);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("AutoNode web UI: http://{addr}");
    axum::serve(listener, app).await.map_err(std::io::Error::other)
}
