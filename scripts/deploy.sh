#!/usr/bin/env bash
# Deploy the delivery escrow contract to Stellar testnet, initialize it with a
# Stellar Asset Contract, then write the public IDs into web/.env.local.
#
# Usage: ./scripts/deploy.sh [identityName] [asset]
# Example: ./scripts/deploy.sh workshop native
# Example: ./scripts/deploy.sh workshop "USDC:G..."
set -euo pipefail

IDENTITY="${1:-workshop}"
ASSET="${2:-native}"
NETWORK="testnet"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WASM="target/wasm32v1-none/release/delivery_escrow.wasm"
ENV_FILE="$ROOT/web/.env.local"

cd "$ROOT"

# 1. Ensure a funded testnet identity exists.
if ! stellar keys ls | grep -qx "$IDENTITY"; then
  echo "Creating and funding testnet identity '$IDENTITY'..."
  stellar keys generate "$IDENTITY" --network "$NETWORK" --fund
fi

# 2. Resolve the source account and deploy the asset's SAC.
ADMIN_ADDRESS=$(stellar keys address "$IDENTITY")
echo "Resolving SAC for '$ASSET'..."
TOKEN_ID=$(stellar contract id asset \
  --asset "$ASSET" \
  --network "$NETWORK")
ASSET_DEPLOY_OUTPUT=$(stellar contract asset deploy \
  --asset "$ASSET" \
  --source-account "$IDENTITY" \
  --network "$NETWORK" 2>&1) || {
    if [[ "$ASSET_DEPLOY_OUTPUT" != *"ExistingValue"* &&
          "$ASSET_DEPLOY_OUTPUT" != *"already exists"* ]]; then
      echo "$ASSET_DEPLOY_OUTPUT" >&2
      exit 1
    fi
  }
echo "Payment token contract ID: $TOKEN_ID"

# 3. Build only the delivery escrow contract.
echo "Building delivery escrow contract..."
stellar contract build --package delivery-escrow

# 4. Deploy and initialize the escrow atomically.
echo "Deploying escrow to $NETWORK..."
CONTRACT_ID=$(stellar contract deploy \
  --wasm "$WASM" \
  --source-account "$IDENTITY" \
  --network "$NETWORK" \
  -- \
  --admin "$ADMIN_ADDRESS" \
  --token "$TOKEN_ID")
echo "Escrow contract ID: $CONTRACT_ID"

# 5. Write public deployment configuration into web/.env.local.
if [ -f "$ENV_FILE" ]; then
  grep -Ev \
    '^(NEXT_PUBLIC_ESCROW_CONTRACT_ID|NEXT_PUBLIC_PAYMENT_TOKEN_CONTRACT_ID|NEXT_PUBLIC_PAYMENT_ASSET|NEXT_PUBLIC_CONTRACT_ID)=' \
    "$ENV_FILE" > "$ENV_FILE.tmp" || true
  mv "$ENV_FILE.tmp" "$ENV_FILE"
fi
echo "NEXT_PUBLIC_ESCROW_CONTRACT_ID=$CONTRACT_ID" >> "$ENV_FILE"
echo "NEXT_PUBLIC_PAYMENT_TOKEN_CONTRACT_ID=$TOKEN_ID" >> "$ENV_FILE"
echo "NEXT_PUBLIC_PAYMENT_ASSET=$ASSET" >> "$ENV_FILE"

echo ""
echo "Wrote escrow and payment token configuration to web/.env.local"
echo "Restart 'npm run dev' to pick up the new deployment."
