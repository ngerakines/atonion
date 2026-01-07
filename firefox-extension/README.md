# HTTP Signature Verifier

Firefox extension for verifying RFC 9421 HTTP Message Signatures using DID-based public keys.

## Features

- Verifies HTTP signatures on responses
- Fetches and validates DID documents
- Displays verification status in browser toolbar
- History of verification attempts

## Installation

```bash
cd firefox-extension
npm install
npm run build
```

Load in Firefox:
1. Navigate to `about:debugging#/runtime/this-firefox`
2. Click "Load Temporary Add-on"
3. Select `manifest.json`

## Development

```bash
npm run watch
```

## Testing

Start the reference server:

```bash
cd ..
cargo run --release
```

Visit `http://localhost:5000/` in Firefox and check the extension icon.
