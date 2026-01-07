#!/bin/bash
set -e

if ! curl -s -f http://localhost:5000/health > /dev/null 2>&1; then
    echo "Server not running"
    exit 1
fi

echo "Testing HTTP signatures..."

RESPONSE=$(curl -s -i http://localhost:5000/)

if echo "$RESPONSE" | grep -q "signature-input:"; then
    echo "✓ Signature-Input header"
else
    echo "✗ Signature-Input header"
fi

if echo "$RESPONSE" | grep -q "signature:"; then
    echo "✓ Signature header"
else
    echo "✗ Signature header"
fi

if echo "$RESPONSE" | grep -q "content-digest:"; then
    echo "✓ Content-Digest header"
else
    echo "✗ Content-Digest header"
fi
