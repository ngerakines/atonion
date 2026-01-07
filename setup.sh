#!/bin/bash
set -e

if ! podman info > /dev/null 2>&1; then
    echo "Error: Podman is not running"
    exit 1
fi

if [ ! -f .env ]; then
    cp .env.example .env
fi

podman-compose build
podman-compose up -d

sleep 30
ONION_ADDRESS=$(podman exec atproto-tor cat /var/lib/tor/hidden_service/hostname 2>/dev/null || echo "")

if [ -n "$ONION_ADDRESS" ]; then
    if grep -q "^ONION_ADDRESS=" .env; then
        sed -i.bak "s|^ONION_ADDRESS=.*|ONION_ADDRESS=$ONION_ADDRESS|" .env
        rm -f .env.bak
    else
        echo "ONION_ADDRESS=$ONION_ADDRESS" >> .env
    fi

    podman-compose down
    podman-compose up -d
fi

echo "Setup complete"
echo "Clearnet: http://localhost:5001"
echo "Onion: http://$ONION_ADDRESS"
