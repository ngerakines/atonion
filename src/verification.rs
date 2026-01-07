use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use std::collections::HashMap;

use crate::did::{DidDocument, VerificationMethod};

#[derive(Debug)]
pub enum VerificationResult {
    Valid,
    InvalidSignature,
    MissingHeaders,
    InvalidKeyId,
    KeyNotFound,
    ParseError(String),
}

pub fn verify_http_signature(
    signature_input: &str,
    signature: &str,
    did_document: &DidDocument,
    request_components: &HashMap<String, String>,
) -> VerificationResult {
    let params = match parse_signature_input(signature_input) {
        Ok(p) => p,
        Err(e) => return VerificationResult::ParseError(e),
    };

    let key_id = match params.get("keyid") {
        Some(k) => k,
        None => return VerificationResult::InvalidKeyId,
    };

    // Find verification method in DID document
    let verification_method = match find_verification_method(did_document, key_id) {
        Some(vm) => vm,
        None => return VerificationResult::KeyNotFound,
    };

    // Parse public key from multibase
    let public_key = match parse_public_key_multibase(&verification_method.public_key_multibase) {
        Ok(k) => k,
        Err(e) => return VerificationResult::ParseError(e),
    };

    // Parse signature
    // Format: sig1=:base64signature:
    let signature_bytes = match parse_signature_value(signature) {
        Ok(s) => s,
        Err(e) => return VerificationResult::ParseError(e),
    };

    // Reconstruct signature base
    let signature_base = match build_signature_base_from_params(&params, request_components) {
        Ok(b) => b,
        Err(e) => return VerificationResult::ParseError(e),
    };

    // Verify signature
    let signature = match Signature::from_bytes(&signature_bytes) {
        Ok(s) => s,
        Err(_) => return VerificationResult::ParseError("Invalid signature format".to_string()),
    };

    match public_key.verify(signature_base.as_bytes(), &signature) {
        Ok(_) => VerificationResult::Valid,
        Err(_) => VerificationResult::InvalidSignature,
    }
}

/// Parse signature-input header into parameters
fn parse_signature_input(input: &str) -> Result<HashMap<String, String>, String> {
    let mut params = HashMap::new();

    // Extract sig1=(...) portion
    if !input.starts_with("sig1=") {
        return Err("Signature-Input must start with sig1=".to_string());
    }

    // Parse parameters after the component list
    let parts: Vec<&str> = input.split(';').collect();
    for part in parts.iter().skip(1) {
        // Skip the first part which is sig1=(...)
        let kv: Vec<&str> = part.trim().splitn(2, '=').collect();
        if kv.len() == 2 {
            let key = kv[0].trim();
            let value = kv[1].trim().trim_matches('"');
            params.insert(key.to_string(), value.to_string());
        }
    }

    Ok(params)
}

/// Parse signature header to extract signature bytes
fn parse_signature_value(sig: &str) -> Result<Vec<u8>, String> {
    // Format: sig1=:base64signature:
    if !sig.starts_with("sig1=:") || !sig.ends_with(':') {
        return Err("Invalid signature format".to_string());
    }

    let b64_sig = &sig[6..sig.len() - 1]; // Remove "sig1=:" and trailing ":"
    BASE64
        .decode(b64_sig)
        .map_err(|_| "Failed to decode base64 signature".to_string())
}

/// Find verification method in DID document by ID
fn find_verification_method<'a>(
    doc: &'a DidDocument,
    key_id: &str,
) -> Option<&'a VerificationMethod> {
    doc.verification_method
        .iter()
        .find(|vm| vm.id == key_id || vm.id.ends_with(key_id))
}

/// Parse multibase-encoded public key
fn parse_public_key_multibase(multibase_key: &str) -> Result<VerifyingKey, String> {
    let (_, decoded) = multibase::decode(multibase_key)
        .map_err(|_| "Failed to decode multibase key".to_string())?;

    // Skip multicodec prefix for Ed25519 (0xed 0x01)
    let key_bytes = if decoded.len() == 34 && decoded[0] == 0xed && decoded[1] == 0x01 {
        &decoded[2..]
    } else if decoded.len() == 32 {
        &decoded[..]
    } else {
        return Err("Invalid key length for Ed25519".to_string());
    };

    let key_array: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| "Invalid Ed25519 key bytes".to_string())?;

    VerifyingKey::from_bytes(&key_array)
        .map_err(|_| "Failed to parse Ed25519 verifying key".to_string())
}

/// Build signature base from parameters and request components
fn build_signature_base_from_params(
    params: &HashMap<String, String>,
    components: &HashMap<String, String>,
) -> Result<String, String> {
    let mut base = String::new();

    // Add each covered component
    // This is a simplified version - in production, properly parse the component list
    for (name, value) in components {
        base.push_str(&format!("\"{}\": {}\n", name, value));
    }

    // Add signature params
    base.push_str(&format!(
        "\"@signature-params\": (\"@method\" \"@authority\" \"@path\" \"content-digest\");created={};keyid=\"{}\";alg=\"ed25519\"",
        params.get("created").unwrap_or(&"0".to_string()),
        params.get("keyid").unwrap_or(&"".to_string())
    ));

    Ok(base)
}

/// Verify bidirectional DID association between clearnet and onion
pub fn verify_bidirectional_association(
    clearnet_did: &DidDocument,
    onion_did: &DidDocument,
) -> bool {
    // Check that clearnet DID references onion DID
    let clearnet_references_onion = clearnet_did
        .also_known_as
        .contains(&onion_did.id);

    // Check that onion DID references clearnet DID
    let onion_references_clearnet = onion_did
        .also_known_as
        .contains(&clearnet_did.id);

    // Check that onion DID has clearnet DID as controller
    let correct_controller = onion_did.controller.as_ref() == Some(&clearnet_did.id);

    clearnet_references_onion && onion_references_clearnet && correct_controller
}

/// Verify that verification methods are properly shared
pub fn verify_shared_verification_method(
    clearnet_did: &DidDocument,
    onion_did: &DidDocument,
) -> bool {
    // Find the http-sig verification method in both documents
    let clearnet_http_sig = clearnet_did
        .verification_method
        .iter()
        .find(|vm| vm.id.ends_with("#http-sig"));

    let onion_http_sig = onion_did
        .verification_method
        .iter()
        .find(|vm| vm.id.ends_with("#http-sig"));

    match (clearnet_http_sig, onion_http_sig) {
        (Some(clearnet_vm), Some(onion_vm)) => {
            // Verify same public key
            let same_key = clearnet_vm.public_key_multibase == onion_vm.public_key_multibase;

            // Verify onion VM is controlled by clearnet DID
            let correct_controller = onion_vm.controller == clearnet_did.id;

            same_key && correct_controller
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::did::{build_clearnet_did_document, build_onion_did_document};

    #[test]
    fn test_parse_signature_input() {
        let input = r#"sig1=("@method" "@authority" "@path" "content-digest");created=1730383435;keyid="did:web:example.com#http-sig";alg="ed25519""#;
        let params = parse_signature_input(input).unwrap();

        assert_eq!(params.get("created"), Some(&"1730383435".to_string()));
        assert_eq!(
            params.get("keyid"),
            Some(&"did:web:example.com#http-sig".to_string())
        );
        assert_eq!(params.get("alg"), Some(&"ed25519".to_string()));
    }

    #[test]
    fn test_verify_bidirectional_association() {
        let clearnet = build_clearnet_did_document(
            "example.com",
            Some("test.onion"),
            "zKey1",
            "zKey2",
        );
        let onion = build_onion_did_document("test.onion", "example.com", "zKey1", "zKey3");

        assert!(verify_bidirectional_association(&clearnet, &onion));
    }

    #[test]
    fn test_verify_shared_verification_method() {
        let shared_key = "zDnaemAvAGMvwpRy7HsaHfv9Bh92N7rtH21TErzqf8HQo";
        let clearnet = build_clearnet_did_document("example.com", Some("test.onion"), shared_key, "zKey2");
        let onion = build_onion_did_document("test.onion", "example.com", shared_key, "zKey3");

        assert!(verify_shared_verification_method(&clearnet, &onion));
    }
}
