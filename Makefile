.PHONY: help build up down restart logs logs-clearnet logs-onion logs-tor clean onion-address test

help: ## Show this help message
	@echo 'Usage: make [target]'
	@echo ''
	@echo 'Available targets:'
	@awk 'BEGIN {FS = ":.*?## "} /^[a-zA-Z_-]+:.*?## / {printf "  %-20s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: ## Build all Podman images
	podman-compose build

up: ## Start all services
	podman-compose up -d
	@echo "Waiting for services to start..."
	@sleep 5
	@echo ""
	@echo "Services started. Get your onion address with: make onion-address"

up-cloudflare: ## Start services including Cloudflare tunnel
	podman compose --profile cloudflare up -d

down: ## Stop all services
	podman-compose down

restart: down up ## Restart all services

logs: ## Show logs from all services
	podman-compose logs -f

logs-clearnet: ## Show logs from clearnet service
	podman-compose logs -f web-clearnet

logs-onion: ## Show logs from onion service
	podman-compose logs -f web-onion

logs-tor: ## Show logs from Tor service
	podman-compose logs -f tor

clean: ## Stop services and remove volumes
	podman-compose down -v
	@echo "All services stopped and volumes removed"

onion-address: ## Display the onion address
	@echo "Your onion address:"
	@podman exec atproto-tor cat /var/lib/tor/hidden_service/hostname 2>/dev/null || echo "Tor service not running or address not yet generated"

status: ## Show status of all services
	@podman-compose ps

test-clearnet: ## Test clearnet endpoints
	@echo "Testing clearnet service..."
	@echo ""
	@echo "=== Home page ==="
	@curl -s http://localhost:5001/ | head -20
	@echo ""
	@echo "=== ATProto DID ==="
	@curl -s http://localhost:5001/.well-known/atproto-did
	@echo ""
	@echo "=== DID Document ==="
	@curl -s http://localhost:5001/.well-known/did.json | python3 -m json.tool
	@echo ""

test-onion: ## Test onion service (requires onion address in .env)
	@echo "Testing onion service..."
	@if [ -f .env ]; then \
		. .env && \
		if [ -n "$$ONION_ADDRESS" ]; then \
			echo "=== Home page ===" && \
			curl -s --socks5-hostname localhost:9050 http://$$ONION_ADDRESS/ | head -20 && \
			echo "" && \
			echo "=== DID Document ===" && \
			curl -s --socks5-hostname localhost:9050 http://$$ONION_ADDRESS/.well-known/did.json | python3 -m json.tool; \
		else \
			echo "ONION_ADDRESS not set in .env file"; \
		fi \
	else \
		echo ".env file not found"; \
	fi

test-health: ## Check health of all services
	@echo "Checking service health..."
	@echo ""
	@echo "Clearnet service:"
	@curl -s http://localhost:5001/health | python3 -m json.tool || echo "Service not responding"
	@echo ""

shell-clearnet: ## Open shell in clearnet container
	podman exec -it atproto-clearnet /bin/bash

shell-onion: ## Open shell in onion container
	podman exec -it atproto-onion /bin/bash

shell-tor: ## Open shell in Tor container
	podman exec -it atproto-tor /bin/sh

setup: ## Initial setup - copy .env.example to .env
	@if [ ! -f .env ]; then \
		cp .env.example .env; \
		echo ".env file created. Please edit it with your configuration."; \
	else \
		echo ".env file already exists."; \
	fi

update-env: onion-address ## Update .env with onion address
	@ONION=$$(podman exec atproto-tor cat /var/lib/tor/hidden_service/hostname 2>/dev/null) && \
	if [ -n "$$ONION" ]; then \
		if grep -q "^ONION_ADDRESS=" .env; then \
			sed -i.bak "s|^ONION_ADDRESS=.*|ONION_ADDRESS=$$ONION|" .env && \
			echo "Updated ONION_ADDRESS in .env to: $$ONION"; \
		else \
			echo "ONION_ADDRESS=$$ONION" >> .env && \
			echo "Added ONION_ADDRESS to .env: $$ONION"; \
		fi; \
		echo "Restart services with: make restart"; \
	else \
		echo "Could not get onion address. Is Tor running?"; \
	fi
