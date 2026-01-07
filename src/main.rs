use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

use axum::{
    extract::State,
    middleware,
    response::{Html, IntoResponse, Json, Response},
    routing::get,
    Router,
};
use chrono::Utc;
use serde::Serialize;
use std::env;
use std::sync::Arc;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod did;
mod http_signatures;

use did::{build_clearnet_did_document, build_onion_did_document, DidDocument};
use http_signatures::{http_signature_middleware, SigningState};

#[derive(Clone)]
struct AppState {
    did: String,
    domain: String,
    onion_address: Option<String>,
    is_onion_service: bool,
    document: DidDocument,
    clearnet_domain: Option<String>, // For onion services
    signing_state: SigningState,
}

#[derive(Serialize)]
struct HealthResponse {
    status: String,
    service_type: String,
}

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "foci26=debug,tower_http=debug,axum=trace".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Load environment variables from .env file if present
    let _ = dotenvy::dotenv();

    // Read configuration from environment
    let domain = env::var("DOMAIN").unwrap_or_else(|_| "example.com".to_string());
    let onion_address = env::var("ONION_ADDRESS").ok().filter(|s| !s.is_empty());
    let clearnet_domain = env::var("CLEARNET_DOMAIN").ok().filter(|s| !s.is_empty());

    // Determine if this is an onion service or clearnet service
    let is_onion_service = domain.ends_with(".onion");

    // Initialize HTTP signature signing state
    let signing_state = SigningState::from_env()
        .expect("Failed to load signing key - ensure SIGNING_KEY environment variable is set");

    let did = signing_state.did.clone();
    let http_sig_public_key = signing_state.public_key_multibase();

    tracing::info!("Service type: {}", if is_onion_service { "onion" } else { "clearnet" });
    tracing::info!("DID: {}", did);
    tracing::info!("Domain: {}", domain);

    // Build appropriate DID document
    let document = if is_onion_service {
        // This is an onion service
        let clearnet = clearnet_domain
            .as_ref()
            .expect("CLEARNET_DOMAIN must be set for onion services");

        tracing::info!("Building onion DID document with clearnet association: {}", clearnet);

        // For onion service, we use a placeholder for onion-specific primary key
        // In production, this would be derived from the onion service's private key
        build_onion_did_document(
            &domain,
            clearnet,
            &http_sig_public_key,
            "zQ3shuN9tCPHRLmMYkG42rS4T66FgH9PL8cMKdVJQEo5MH2", // Placeholder
        )
    } else {
        // This is a clearnet service
        tracing::info!(
            "Building clearnet DID document{}",
            if onion_address.is_some() {
                " with onion association"
            } else {
                ""
            }
        );

        build_clearnet_did_document(
            &domain,
            onion_address.as_deref(),
            &http_sig_public_key,
            "zQ3shXjHeiBuRCKPxWkfzpTr6FvNHqxFLZqvaoG8yKHRqmQbE", // Placeholder
        )
    };

    let state = Arc::new(AppState {
        did,
        domain,
        onion_address,
        is_onion_service,
        document,
        clearnet_domain,
        signing_state: signing_state.clone(),
    });

    // Build the application routes with HTTP signature middleware
    // The key is to use route_layer which applies middleware to specific routes
    let app = Router::new()
        .route("/", get(home))
        .route("/.well-known/atproto-did", get(atproto_did))
        .route("/.well-known/did.json", get(did_document))
        .route("/health", get(health))
        .route_layer(middleware::from_fn_with_state(
            signing_state,
            http_signature_middleware,
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    // Bind to 0.0.0.0:5000
    let listener = tokio::net::TcpListener::bind("0.0.0.0:5000")
        .await
        .expect("Failed to bind to port 5000");

    tracing::info!("Listening on {}", listener.local_addr().unwrap());

    axum::serve(listener, app)
        .await
        .expect("Server failed to start");
}

async fn home(State(state): State<Arc<AppState>>) -> Html<String> {
    let current_time = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");

    let service_info = if state.is_onion_service {
        format!(
            r#"<div class="info onion">
                <h2>🧅 Onion Service</h2>
                <p><strong>Onion Address:</strong> <code>{}</code></p>
                <p><strong>Clearnet Association:</strong> <code>{}</code></p>
                <p><strong>Controller DID:</strong> <code>did:web:{}</code></p>
                <p class="note">This onion service is cryptographically associated with the clearnet domain via HTTP signatures (RFC 9421).</p>
            </div>"#,
            state.domain,
            state.clearnet_domain.as_ref().unwrap_or(&"N/A".to_string()),
            state.clearnet_domain.as_ref().unwrap_or(&"N/A".to_string())
        )
    } else if let Some(ref onion) = state.onion_address {
        format!(
            r#"<div class="info clearnet">
                <h2>🌐 Clearnet Service with Onion Association</h2>
                <p><strong>Domain:</strong> <code>{}</code></p>
                <p><strong>Associated Onion:</strong> <code>{}</code></p>
                <p class="note">This service has a verified onion alternative. Check the DID document for bidirectional association.</p>
            </div>"#,
            state.domain, onion
        )
    } else {
        format!(
            r#"<div class="info clearnet">
                <h2>🌐 Clearnet Service</h2>
                <p><strong>Domain:</strong> <code>{}</code></p>
                <p class="note">No onion service association configured.</p>
            </div>"#,
            state.domain
        )
    };

    let html = format!(
        r#"<!DOCTYPE html>
<html>
<head>
    <title>{domain}</title>
    <style>
        body {{
            font-family: system-ui, -apple-system, sans-serif;
            max-width: 900px;
            margin: 50px auto;
            padding: 20px;
            line-height: 1.6;
            background: #f9f9f9;
        }}
        h1 {{
            color: #333;
            border-bottom: 3px solid #0066cc;
            padding-bottom: 10px;
        }}
        .info {{
            background: white;
            padding: 25px;
            border-radius: 8px;
            margin: 20px 0;
            box-shadow: 0 2px 4px rgba(0,0,0,0.1);
        }}
        .info.onion {{
            border-left: 4px solid #7d4698;
        }}
        .info.clearnet {{
            border-left: 4px solid #0066cc;
        }}
        .note {{
            background: #fffbea;
            border-left: 3px solid #f0b429;
            padding: 10px;
            margin-top: 15px;
            font-size: 0.9em;
        }}
        code {{
            background: #e8e8e8;
            padding: 3px 8px;
            border-radius: 4px;
            font-family: 'Monaco', 'Courier New', monospace;
            font-size: 0.9em;
        }}
        .technical {{
            background: #f0f7ff;
            padding: 20px;
            border-radius: 8px;
            margin: 20px 0;
        }}
        .technical h3 {{
            margin-top: 0;
            color: #0066cc;
        }}
        ul {{
            line-height: 2;
        }}
        a {{
            color: #0066cc;
            text-decoration: none;
        }}
        a:hover {{
            text-decoration: underline;
        }}
        .badge {{
            display: inline-block;
            background: #0066cc;
            color: white;
            padding: 3px 10px;
            border-radius: 12px;
            font-size: 0.85em;
            margin-left: 10px;
        }}
    </style>
</head>
<body>
    <h1>DID-Based Onion-Clearnet Verification <span class="badge">RFC 9421</span></h1>
    <p>Current time: <strong>{time}</strong></p>

    {service_info}

    <div class="technical">
        <h3>🔐 HTTP Signatures (RFC 9421)</h3>
        <p>Every response from this service is cryptographically signed using <strong>Ed25519</strong> signatures.
        Check the following headers:</p>
        <ul>
            <li><code>Signature-Input</code>: Signature metadata and covered components</li>
            <li><code>Signature</code>: Base64-encoded Ed25519 signature</li>
            <li><code>Content-Digest</code>: SHA-256 hash of response body</li>
        </ul>
    </div>

    <div class="info">
        <h2>📋 Identity Information</h2>
        <p><strong>DID:</strong> <code>{did}</code></p>
        <p><strong>Service Type:</strong> {service_type}</p>
    </div>

    <div class="info">
        <h2>🔗 Available Endpoints</h2>
        <ul>
            <li><a href="/.well-known/atproto-did"><code>/.well-known/atproto-did</code></a> - ATProto DID string</li>
            <li><a href="/.well-known/did.json"><code>/.well-known/did.json</code></a> - Full DID document with verification methods</li>
            <li><a href="/health"><code>/health</code></a> - Service health check</li>
        </ul>
    </div>

    <div class="technical">
        <h3>📖 Learn More</h3>
        <p>This implementation demonstrates the approach described in <em>"Verifying Onion-Clearnet Website
        Relationships Using ATProtocol Identities and HTTP Signatures"</em>.</p>
        <p>Key features:</p>
        <ul>
            <li>Bidirectional DID document associations</li>
            <li>Cryptographic verification via HTTP signatures</li>
            <li>Self-sovereign identity without CA dependencies</li>
            <li>Transparent public audit trail</li>
        </ul>
    </div>
</body>
</html>"#,
        time = current_time,
        did = state.did,
        domain = state.domain,
        service_type = if state.is_onion_service {
            "Tor Onion Service"
        } else {
            "Clearnet HTTPS"
        },
        service_info = service_info,
    );

    Html(html)
}

async fn atproto_did(State(state): State<Arc<AppState>>) -> Response {
    (
        [(axum::http::header::CONTENT_TYPE, "text/plain")],
        state.did.clone(),
    )
        .into_response()
}

async fn did_document(State(state): State<Arc<AppState>>) -> Json<DidDocument> {
    Json(state.document.clone())
}

async fn health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        service_type: if state.is_onion_service {
            "onion".to_string()
        } else {
            "clearnet".to_string()
        },
    })
}
