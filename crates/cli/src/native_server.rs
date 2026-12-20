// Native HTTP server for Chronos - serves web/dist and web/dist/pkg on localhost
// Zero dependencies beyond axum + tower-http, minimal memory footprint
// Also provides Tauri invoke handlers for LocalAI integration

#[cfg(feature = "native_server")]
mod native_server_impl {
    use axum::{
        http::{header, StatusCode},
        response::{Html, IntoResponse, Response},
        routing::get,
        Router,
    };
    use std::net::SocketAddr;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use tokio::signal;
    use tower_http::services::ServeDir;
    use tracing::{info};

    #[cfg(feature = "tauri")]
    use chronos_core::{Interner, ExprBuilder, ExprId};
    #[cfg(feature = "tauri")]
    use chronos_parser::{parse_auto, parse_latex, parse_ascii};
    #[cfg(feature = "tauri")]
    use chronos_neural::local_ai::{LocalAIEngine, LocalAIConfig, LocalModelType, ReasoningEffort};

    const DEFAULT_PORT: u16 = 8080;

    /// Creates a router serving static files from the given directory with SPA fallback
    fn serve_static(dir: PathBuf) -> Router {
        let index_html = dir.join("index.html");

        // Serve static files with proper MIME types
        let serve_dir = ServeDir::new(&dir)
            .append_index_html_on_directories(true)
            .precompressed_gzip()
            .precompressed_br()
            .not_found_service(get(move || {
                let index_html = index_html.clone();
                async move {
                    match tokio::fs::read_to_string(&index_html).await {
                        Ok(html) => Html(html).into_response(),
                        Err(_) => (
                            StatusCode::NOT_FOUND,
                            "index.html not found - run build in web/",
                        )
                            .into_response(),
                    }
                }
            }));

        Router::new().fallback_service(serve_dir)
    }

    /// Runs the server with graceful shutdown on SIGINT
    pub async fn run_server(port: u16) -> anyhow::Result<()> {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let project_root = manifest_dir.parent().unwrap().parent().unwrap();
        let web_dist = project_root.join("web").join("dist");
        let web_pkg = project_root.join("web").join("dist").join("pkg");

        // Verify web/dist exists
        if !web_dist.exists() {
            anyhow::bail!("web/dist not found at {:?} - run build first", web_dist);
        }

        // Create router: /pkg -> web/dist/pkg, /* -> web/dist with SPA fallback
        let app = Router::new()
            .nest_service("/pkg", ServeDir::new(&web_pkg))
            .merge(serve_static(web_dist));

        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        info!("Chronos running at http://{}", addr);

        let listener = tokio::net::TcpListener::bind(addr).await?;

        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await?;

        Ok(())
    }

    /// Waits for Ctrl+C (SIGINT)
    async fn shutdown_signal() {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
        info!("Received Ctrl+C, shutting down gracefully...");
    }

    /// Tauri invoke handler: Translate natural language to Chronos command using LocalAI
    ///
    /// Called from web frontend via `invoke('local_ai_translate', { input })`
    #[cfg(feature = "tauri")]
    #[tauri::command]
    pub async fn local_ai_translate(input: String) -> Result<String, String> {
        let config = LocalAIConfig {
            model_type: LocalModelType::Qwen25_05B,
            reasoning_effort: ReasoningEffort::Max,
            max_tokens: 512,
            temperature: 0.1,
            use_webgpu: false, // CPU for native
            model_path: None,
        };

        let mut engine = LocalAIEngine::new(config).await
            .map_err(|e| format!("LocalAI init failed: {}", e))?;

        engine.load().await
            .map_err(|e| format!("LocalAI load failed: {}", e))?;

        let interner = Arc::new(Interner::new());
        let result = engine.translate_natural_language_local(&input, &chronos_core::ReasoningContext::new(Arc::clone(&interner))).await
            .map_err(|e| format!("LocalAI translate failed: {}", e))?;

        serde_json::to_string(&result)
            .map_err(|e| format!("Serialization failed: {}", e))
    }

    /// Tauri invoke handler: Predict next tactic using LocalAI
    ///
    /// Called from web frontend via `invoke('local_ai_predict_tactic', { goal, context, budget })`
    #[cfg(feature = "tauri")]
    #[tauri::command]
    pub async fn local_ai_predict_tactic(
        goal: String,
        context: String,
        budget: u32,
    ) -> Result<String, String> {
        let config = LocalAIConfig {
            model_type: LocalModelType::Qwen25_05B,
            reasoning_effort: ReasoningEffort::Max,
            max_tokens: 512,
            temperature: 0.1,
            use_webgpu: false,
            model_path: None,
        };

        let mut engine = LocalAIEngine::new(config).await
            .map_err(|e| format!("LocalAI init failed: {}", e))?;

        engine.load().await
            .map_err(|e| format!("LocalAI load failed: {}", e))?;

        let interner = Arc::new(Interner::new());
        let goal_id = ExprId::from(goal.parse::<u32>().unwrap_or(0));
        let context_obj = chronos_core::ReasoningContext::new(Arc::clone(&interner));

        let results = engine.predict_tactic_local(goal_id, &context_obj, budget).await
            .map_err(|e| format!("LocalAI predict failed: {}", e))?;

        serde_json::to_string(&results)
            .map_err(|e| format!("Serialization failed: {}", e))
    }

    /// Tauri invoke handler: Select premises using LocalAI
    ///
    /// Called from web frontend via `invoke('local_ai_select_premises', { goal, candidates, k })`
    #[cfg(feature = "tauri")]
    #[tauri::command]
    pub async fn local_ai_select_premises(
        goal: String,
        candidates: Vec<String>,
        k: usize,
    ) -> Result<String, String> {
        let config = LocalAIConfig {
            model_type: LocalModelType::Qwen25_05B,
            reasoning_effort: ReasoningEffort::Max,
            max_tokens: 512,
            temperature: 0.1,
            use_webgpu: false,
            model_path: None,
        };

        let mut engine = LocalAIEngine::new(config).await
            .map_err(|e| format!("LocalAI init failed: {}", e))?;

        engine.load().await
            .map_err(|e| format!("LocalAI load failed: {}", e))?;

        let interner = Arc::new(Interner::new());
        let goal_id = ExprId::from(goal.parse::<u32>().unwrap_or(0));
        let candidate_ids: Vec<ExprId> = candidates.iter()
            .map(|c| ExprId::from(c.parse::<u32>().unwrap_or(0)))
            .collect();
        let context_obj = chronos_core::ReasoningContext::new(Arc::clone(&interner));

        let results = engine.select_premises_local(goal_id, &candidate_ids, k, &context_obj).await
            .map_err(|e| format!("LocalAI select failed: {}", e))?;

        serde_json::to_string(&results)
            .map_err(|e| format!("Serialization failed: {}", e))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use axum::body::Body;
        use axum::http::Request;
        use tower::ServiceExt;

        #[tokio::test]
        async fn test_serve_static_creation() {
            let router = serve_static(PathBuf::from("web/dist"));
            let request = Request::builder().uri("/").body(Body::empty()).unwrap();
            let _response = router.oneshot(request).await.unwrap();
        }

        #[tokio::test]
        async fn test_run_server_validation() {
            let result = run_server(0).await;
            // Should fail because web/dist doesn't exist in test context
            assert!(result.is_err());
        }
    }
}

#[cfg(feature = "native_server")]
pub use native_server_impl::*;