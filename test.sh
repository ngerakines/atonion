#!/bin/bash

if [ -f .env ]; then
    source .env
fi

test_endpoint() {
    local name=$1
    local url=$2

    if [[ $url == *".onion"* ]]; then
        response=$(curl -s -w "\n%{http_code}" --socks5-hostname localhost:9050 "$url" 2>/dev/null)
    else
        response=$(curl -s -w "\n%{http_code}" "$url" 2>/dev/null)
    fi

    status_code=$(echo "$response" | tail -n1)

    if [ "$status_code" = "200" ]; then
        echo "✓ $name"
        return 0
    else
        echo "✗ $name (HTTP $status_code)"
        return 1
    fi
}

echo "Testing endpoints..."
test_endpoint "Clearnet home" "http://localhost:5001/"
test_endpoint "Clearnet health" "http://localhost:5001/health"
test_endpoint "Clearnet DID" "http://localhost:5001/.well-known/did.json"

if [ -n "$ONION_ADDRESS" ]; then
    test_endpoint "Onion home" "http://$ONION_ADDRESS/"
    test_endpoint "Onion DID" "http://$ONION_ADDRESS/.well-known/did.json"
fi
