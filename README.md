# DID-Based Onion-Clearnet Verification

Reference implementation for cryptographic verification of onion-clearnet website relationships using ATProtocol DID identities and RFC 9421 HTTP Message Signatures.

## Features

- Bidirectional DID association
- HTTP message signatures (RFC 9421)
- W3C DID documents
- Ed25519 signatures

## Setup

Generate signing key:

```bash
./generate_signing_key.sh
```

Create `.env`:

```bash
DOMAIN=example.com
DID=did:web:example.com
SIGNING_KEY=<base64-key>
ONION_ADDRESS=<optional>
CLEARNET_DOMAIN=<optional>
```

Run:

```bash
cargo run --release
```

## Testing

```bash
curl http://localhost:5000/.well-known/did.json
./test.sh
```

## Project Structure

```
src/
├── main.rs
├── did.rs
├── http_signatures.rs
└── verification.rs
```
