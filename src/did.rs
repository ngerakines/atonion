use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DidDocument {
    #[serde(rename = "@context")]
    pub context: Vec<String>,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controller: Option<String>,
    #[serde(rename = "alsoKnownAs", skip_serializing_if = "Vec::is_empty")]
    pub also_known_as: Vec<String>,
    #[serde(rename = "verificationMethod")]
    pub verification_method: Vec<VerificationMethod>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub authentication: Vec<String>,
    #[serde(rename = "assertionMethod", skip_serializing_if = "Vec::is_empty")]
    pub assertion_method: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub service: Vec<Service>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationMethod {
    pub id: String,
    #[serde(rename = "type")]
    pub vm_type: String,
    pub controller: String,
    #[serde(rename = "publicKeyMultibase")]
    pub public_key_multibase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Service {
    pub id: String,
    #[serde(rename = "type")]
    pub service_type: String,
    #[serde(rename = "serviceEndpoint")]
    pub service_endpoint: String,
    #[serde(flatten)]
    pub properties: HashMap<String, serde_json::Value>,
}

impl DidDocument {
    pub fn builder(id: String) -> DidDocumentBuilder {
        DidDocumentBuilder {
            id,
            controller: None,
            context: vec![
                "https://www.w3.org/ns/did/v1".to_string(),
                "https://w3id.org/security/multikey/v1".to_string(),
            ],
            also_known_as: Vec::new(),
            verification_method: Vec::new(),
            authentication: Vec::new(),
            assertion_method: Vec::new(),
            service: Vec::new(),
        }
    }
}

pub struct DidDocumentBuilder {
    id: String,
    controller: Option<String>,
    context: Vec<String>,
    also_known_as: Vec<String>,
    verification_method: Vec<VerificationMethod>,
    authentication: Vec<String>,
    assertion_method: Vec<String>,
    service: Vec<Service>,
}

impl DidDocumentBuilder {
    pub fn controller(mut self, controller: String) -> Self {
        self.controller = Some(controller);
        self
    }

    pub fn add_context(mut self, context: String) -> Self {
        if !self.context.contains(&context) {
            self.context.push(context);
        }
        self
    }

    pub fn add_also_known_as(mut self, aka: String) -> Self {
        if !self.also_known_as.contains(&aka) {
            self.also_known_as.push(aka);
        }
        self
    }

    pub fn add_verification_method(
        self,
        id: String,
        vm_type: String,
        controller: String,
        public_key_multibase: String,
    ) -> Self {
        let mut builder = self;
        builder.verification_method.push(VerificationMethod {
            id,
            vm_type,
            controller,
            public_key_multibase,
        });
        builder
    }

    pub fn add_multikey(
        self,
        id: String,
        controller: String,
        public_key_multibase: String,
    ) -> Self {
        self.add_verification_method(id, "Multikey".to_string(), controller, public_key_multibase)
    }

    pub fn add_authentication(mut self, reference: String) -> Self {
        if !self.authentication.contains(&reference) {
            self.authentication.push(reference);
        }
        self
    }

    pub fn add_assertion_method(mut self, reference: String) -> Self {
        if !self.assertion_method.contains(&reference) {
            self.assertion_method.push(reference);
        }
        self
    }

    pub fn add_service(mut self, service: Service) -> Self {
        self.service.push(service);
        self
    }

    pub fn build(self) -> DidDocument {
        DidDocument {
            context: self.context,
            id: self.id,
            controller: self.controller,
            also_known_as: self.also_known_as,
            verification_method: self.verification_method,
            authentication: self.authentication,
            assertion_method: self.assertion_method,
            service: self.service,
        }
    }
}

pub fn build_clearnet_did_document(
    domain: &str,
    onion_address: Option<&str>,
    http_sig_public_key: &str,
    primary_public_key: &str,
) -> DidDocument {
    let did = format!("did:web:{}", domain);
    let mut builder = DidDocument::builder(did.clone())
        .add_also_known_as(format!("at://{}", domain));

    // Add onion association if present
    if let Some(onion) = onion_address {
        let onion_did = format!("did:web:{}", onion);
        builder = builder.add_also_known_as(onion_did.clone());
    }

    // Add verification methods
    builder = builder
        .add_multikey(
            format!("{}#primary", did),
            did.clone(),
            primary_public_key.to_string(),
        )
        .add_multikey(
            format!("{}#http-sig", did),
            did.clone(),
            http_sig_public_key.to_string(),
        )
        .add_authentication("#primary".to_string())
        .add_assertion_method("#primary".to_string())
        .add_assertion_method("#http-sig".to_string());

    // Add service endpoints
    builder = builder.add_service(Service {
        id: "#atproto_pds".to_string(),
        service_type: "AtprotoPersonalDataServer".to_string(),
        service_endpoint: format!("https://{}", domain),
        properties: HashMap::new(),
    });

    if let Some(onion) = onion_address {
        builder = builder.add_service(Service {
            id: "#onion-association".to_string(),
            service_type: "OnionServiceAssociation".to_string(),
            service_endpoint: format!("http://{}", onion),
            properties: HashMap::new(),
        });
    }

    builder.build()
}

pub fn build_onion_did_document(
    onion_address: &str,
    clearnet_domain: &str,
    shared_http_sig_key: &str,
    onion_primary_key: &str,
) -> DidDocument {
    let onion_did = format!("did:web:{}", onion_address);
    let clearnet_did = format!("did:web:{}", clearnet_domain);

    DidDocument::builder(onion_did.clone())
        .controller(clearnet_did.clone())
        .add_also_known_as(clearnet_did.clone())
        .add_also_known_as(format!("https://{}", clearnet_domain))
        .add_multikey(
            format!("{}#primary", onion_did),
            onion_did.clone(),
            onion_primary_key.to_string(),
        )
        .add_multikey(
            format!("{}#http-sig", onion_did),
            clearnet_did.clone(), // Controlled by clearnet DID
            shared_http_sig_key.to_string(),
        )
        .add_authentication("#primary".to_string())
        .add_assertion_method("#primary".to_string())
        .add_assertion_method("#http-sig".to_string())
        .add_service(Service {
            id: "#clearnet-association".to_string(),
            service_type: "ClearnetAssociation".to_string(),
            service_endpoint: format!("https://{}", clearnet_domain),
            properties: HashMap::new(),
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clearnet_did_document() {
        let doc = build_clearnet_did_document(
            "example.com",
            Some("example3xbfgragh2ini43t4gblxvycyac5aw4.onion"),
            "zDnaemAvAGMvwpRy7HsaHfv9Bh92N7rtH21TErzqf8HQo",
            "zQ3shXjHeiBuRCKPxWkfzpTr6FvNHqxFLZqvaoG8yKHRqmQbE",
        );

        assert_eq!(doc.id, "did:web:example.com");
        assert!(doc.controller.is_none());
        assert_eq!(doc.also_known_as.len(), 2);
        assert_eq!(doc.verification_method.len(), 2);
        assert_eq!(doc.service.len(), 2);

        // Verify onion association service
        let onion_service = doc
            .service
            .iter()
            .find(|s| s.service_type == "OnionServiceAssociation")
            .unwrap();
        assert_eq!(
            onion_service.service_endpoint,
            "http://example3xbfgragh2ini43t4gblxvycyac5aw4.onion"
        );
    }

    #[test]
    fn test_onion_did_document() {
        let doc = build_onion_did_document(
            "example3xbfgragh2ini43t4gblxvycyac5aw4.onion",
            "example.com",
            "zDnaemAvAGMvwpRy7HsaHfv9Bh92N7rtH21TErzqf8HQo",
            "zQ3shuN9tCPHRLmMYkG42rS4T66FgH9PL8cMKdVJQEo5MH2",
        );

        assert_eq!(
            doc.id,
            "did:web:example3xbfgragh2ini43t4gblxvycyac5aw4.onion"
        );
        assert_eq!(doc.controller, Some("did:web:example.com".to_string()));

        // Verify http-sig verification method has clearnet controller
        let http_sig_vm = doc
            .verification_method
            .iter()
            .find(|vm| vm.id.ends_with("#http-sig"))
            .unwrap();
        assert_eq!(http_sig_vm.controller, "did:web:example.com");
    }

    #[test]
    fn test_bidirectional_association() {
        let clearnet = build_clearnet_did_document(
            "example.com",
            Some("test.onion"),
            "zKey1",
            "zKey2",
        );
        let onion = build_onion_did_document("test.onion", "example.com", "zKey1", "zKey3");

        // Verify bidirectional references
        assert!(clearnet
            .also_known_as
            .contains(&"did:web:test.onion".to_string()));
        assert!(onion
            .also_known_as
            .contains(&"did:web:example.com".to_string()));
    }
}
