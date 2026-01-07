use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, HeaderName, HeaderValue},
    middleware::Next,
    response::Response,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use http_body_util::BodyExt;
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[derive(Clone)]
pub struct SigningState {
    pub did: String,
    pub signing_key: Arc<SigningKey>,
    pub verifying_key: Arc<VerifyingKey>,
}

impl SigningState {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let did = std::env::var("DID").unwrap_or_else(|_| "did:web:example.com".to_string());

        // Load signing key from environment
        let signing_key_str = std::env::var("SIGNING_KEY")
            .map_err(|_| "SIGNING_KEY environment variable not set")?;

        let signing_key = parse_signing_key(&signing_key_str)?;
        let verifying_key = signing_key.verifying_key();

        tracing::info!(
            "HTTP signature signing initialized for DID: {}",
            did
        );

        Ok(Self {
            did,
            signing_key: Arc::new(signing_key),
            verifying_key: Arc::new(verifying_key),
        })
    }

    pub fn public_key_multibase(&self) -> String {
        let public_key_bytes = self.verifying_key.as_bytes();
        let mut multicodec_key = vec![0xed, 0x01];
        multicodec_key.extend_from_slice(public_key_bytes);
        multibase::encode(multibase::Base::Base58Btc, &multicodec_key)
    }

    pub fn key_id(&self) -> String {
        format!("{}#http-sig", self.did)
    }
}

fn parse_signing_key(key_str: &str) -> Result<SigningKey, Box<dyn std::error::Error>> {
    if let Ok((_, decoded)) = multibase::decode(key_str) {
        let key_bytes = if decoded.len() == 34 && decoded[0] == 0x80 && decoded[1] == 0x26 {
            &decoded[2..]
        } else if decoded.len() == 32 {
            &decoded[..]
        } else {
            return Err("Invalid key length for Ed25519".into());
        };

        let key_array: [u8; 32] = key_bytes
            .try_into()
            .map_err(|_| "Invalid Ed25519 key bytes")?;

        return Ok(SigningKey::from_bytes(&key_array));
    }

    if let Ok(decoded) = BASE64.decode(key_str) {
        if decoded.len() == 32 {
            let key_array: [u8; 32] = decoded.try_into().unwrap();
            return Ok(SigningKey::from_bytes(&key_array));
        }
    }

    Err("Failed to parse signing key - must be multibase or base64 encoded Ed25519 private key".into())
}

pub async fn http_signature_middleware(
    State(signing_state): State<SigningState>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method().clone();
    let uri = request.uri().clone();
    let authority = uri
        .authority()
        .map(|a| a.to_string())
        .or_else(|| {
            request
                .headers()
                .get(header::HOST)
                .and_then(|h| h.to_str().ok())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "localhost".to_string());

    let response = next.run(request).await;

    let (parts, body) = response.into_parts();

    let body_bytes = match body.collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(e) => {
            tracing::error!("Failed to collect response body: {}", e);
            return Response::builder()
                .status(500)
                .body(Body::from("Internal Server Error"))
                .unwrap();
        }
    };

    let mut hasher = Sha256::new();
    hasher.update(&body_bytes);
    let hash = hasher.finalize();
    let content_digest = format!("sha-256=:{}:", BASE64.encode(hash));

    let created = chrono::Utc::now().timestamp();
    let signature_base = format!(
        "\"@method\": {}\n\"@authority\": {}\n\"@path\": {}\n\"content-digest\": {}\n\"@signature-params\": (\"@method\" \"@authority\" \"@path\" \"content-digest\");created={};keyid=\"{}\";alg=\"ed25519\"",
        method,
        authority,
        uri.path(),
        content_digest,
        created,
        signing_state.key_id()
    );

    tracing::debug!("Signature base:\n{}", signature_base);

    let signature = signing_state.signing_key.sign(signature_base.as_bytes());
    let signature_b64 = BASE64.encode(signature.to_bytes());

    let signature_input = format!(
        r#"sig1=("@method" "@authority" "@path" "content-digest");created={};keyid="{}";alg="ed25519""#,
        created,
        signing_state.key_id()
    );
    let signature_header = format!("sig1=:{}:", signature_b64);

    let mut response = Response::from_parts(parts, Body::from(body_bytes));

    let headers = response.headers_mut();

    if let Ok(value) = HeaderValue::from_str(&content_digest) {
        headers.insert(HeaderName::from_static("content-digest"), value);
    }

    if let Ok(value) = HeaderValue::from_str(&signature_input) {
        headers.insert(HeaderName::from_static("signature-input"), value);
    }

    if let Ok(value) = HeaderValue::from_str(&signature_header) {
        headers.insert(HeaderName::from_static("signature"), value);
    }

    tracing::debug!("Signed response with keyid: {}", signing_state.key_id());

    response
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_signing_key_base64() {
        // Generate a test key
        let key = SigningKey::generate(&mut rand::thread_rng());
        let key_bytes = key.to_bytes();
        let encoded = BASE64.encode(key_bytes);

        let parsed = parse_signing_key(&encoded).unwrap();
        assert_eq!(key_bytes, parsed.to_bytes());
    }

    #[test]
    fn test_public_key_multibase() {
        let key = SigningKey::generate(&mut rand::thread_rng());
        let verifying_key = key.verifying_key();
        let state = SigningState {
            did: "did:web:example.com".to_string(),
            signing_key: Arc::new(key),
            verifying_key: Arc::new(verifying_key),
        };

        let multibase_key = state.public_key_multibase();
        assert!(multibase_key.starts_with('z')); // Base58btc encoding
    }

    #[test]
    fn test_key_id_format() {
        let key = SigningKey::generate(&mut rand::thread_rng());
        let verifying_key = key.verifying_key();
        let state = SigningState {
            did: "did:web:example.com".to_string(),
            signing_key: Arc::new(key),
            verifying_key: Arc::new(verifying_key),
        };

        assert_eq!(state.key_id(), "did:web:example.com#http-sig");
    }

}
