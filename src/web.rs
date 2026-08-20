//! Web 可视化操作界面：axum 服务 + 静态页面 + 节点/事件 REST API

use std::net::SocketAddr;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};
use tower_http::services::{ServeDir, ServeFile};

use crate::{AutoNode, Node, event::EventEnum};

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
    Ok(Json(detail))
}

/// 启动 Web 服务。端口取环境变量 `AUTO_NODE_PORT`，默认 8080。
pub async fn serve(an: AutoNode) -> Result<(), std::io::Error> {
    let port = std::env::var("AUTO_NODE_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8080);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    let app = Router::new()
        .route("/api/nodes", get(list_nodes).post(create_node))
        .route("/api/nodes/{id}", get(get_node).put(update_node))
        .fallback_service(
            ServeDir::new("static").not_found_service(ServeFile::new("static/index.html")),
        )
        .with_state(an);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("AutoNode web UI: http://{addr}");
    axum::serve(listener, app).await.map_err(std::io::Error::other)
}
