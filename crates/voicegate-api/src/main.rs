//! Voicegate API Gateway
//!
//! REST API (following the Rev.ai job API shape) and WebSocket streaming endpoint.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod closegate;
mod handlers;
pub mod metrics;
mod middleware;
mod routes;
mod state;
mod ws;

use state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "voicegate_api=debug,tower_http=debug,axum=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!(
        "Starting Voicegate API Gateway v{}",
        voicegate_common::VOICEGATE_VERSION
    );

    // Initialize Prometheus metrics
    let metrics_handle = metrics::init_metrics();
    tracing::info!("Prometheus metrics initialized");

    // Load configuration
    let mut config = voicegate_common::AppConfig::default();
    config.apply_env_overrides()?;

    // Initialize application state
    let (config_host, config_port) = (config.server.host.clone(), config.server.port);
    let state = Arc::new(AppState::new(config).await?);

    // Build router
    let app = Router::new()
        .merge(routes::health::router())
        .merge(routes::jobs::router())
        .merge(routes::transcripts::router())
        .merge(routes::vocabularies::router())
        .merge(routes::account::router())
        .merge(routes::nlp::router())
        .merge(routes::streaming::router())
        .route(
            "/metrics",
            axum::routing::get(move || {
                let handle = metrics_handle.clone();
                async move { handle.render() }
            }),
        )
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .with_state(state);

    // Start server
    let addr: SocketAddr = format!("{}:{}", config_host, config_port).parse()?;
    tracing::info!("Listening on {}", addr);
    tracing::info!("Metrics available at http://{}/metrics", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
