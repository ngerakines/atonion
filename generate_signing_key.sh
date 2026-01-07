#!/bin/bash
set -e

openssl genpkey -algorithm ED25519 -out signing_key.pem 2>/dev/null
SIGNING_KEY=$(openssl pkey -in signing_key.pem -outform DER 2>/dev/null | tail -c 32 | base64)

echo "Generated signing_key.pem"
echo "Add to .env:"
echo "SIGNING_KEY=$SIGNING_KEY"
