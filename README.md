# Delivery Milestone Payment Escrow

A Stellar testnet application where a business locks courier payment in a
Soroban contract. The courier reports pickup, transit, and delivery milestones.
The customer or designated verifier releases payment after delivery.

## Implemented

- Soroban delivery escrow contract.
- Atomic constructor configuration.
- Stellar Asset Contract custody and transfers.
- `create_delivery`, `fund`, `update_milestone`, `release`, and `refund`.
- Sequential milestone state machine.
- Customer or verifier confirmation.
- Deadline-based refunds.
- Persistent delivery storage with TTL extension.
- Contract events for creation, funding, milestones, release, and refund.
- Freighter wallet integration.
- Next.js workflows for every contract action.
- SHA-256 metadata and evidence commitments.
- Bigint-safe 7-decimal token amount handling.
- Windows and Unix deployment scripts.
- 17 Soroban contract tests.

The current deployment uses the native XLM SAC for the easiest testnet demo.
The same contract accepts a USDC SAC address during deployment.

## Testnet Deployment

```text
Escrow contract:
CBC4QO34G3CUYJCETX34EKCBY2AIXSY3Y2ANRQQ75DKHXTXEFVYHPTLO

Native XLM SAC:
CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC
```

The previous non-constructor deployment remains on testnet for historical smoke
testing but is not used by the application.

## Prerequisites

- Node.js 20 or newer.
- Rust and `wasm32v1-none`.
- Stellar CLI.
- Freighter configured for testnet.

Install the Rust target:

```powershell
rustup target add wasm32v1-none
```

## Run Locally

```powershell
cd web
npm.cmd ci
npm.cmd run dev
```

Open `http://localhost:3000`.

The deployment script writes these values to `web/.env.local`:

```text
NEXT_PUBLIC_ESCROW_CONTRACT_ID=
NEXT_PUBLIC_PAYMENT_TOKEN_CONTRACT_ID=
NEXT_PUBLIC_PAYMENT_ASSET=
```

## Build and Test

```powershell
cargo test -p delivery-escrow
cargo clippy -p delivery-escrow --all-targets -- -D warnings
stellar contract build --package delivery-escrow

cd web
npm.cmd run lint
npm.cmd run build
```

## Deploy

Deploy with native XLM:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass `
  -File scripts\deploy.ps1 `
  -Identity delivery-escrow-demo `
  -Asset native
```

Deploy with a classic Stellar asset:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass `
  -File scripts\deploy.ps1 `
  -Identity delivery-escrow-demo `
  -Asset "USDC:G..."
```

On macOS or Linux:

```bash
./scripts/deploy.sh delivery-escrow-demo native
```

Deployment resolves the asset's deterministic SAC ID, builds the WASM, deploys
the escrow with constructor arguments, and updates `web/.env.local`.

## Contract Policy

```text
Created
  -> Funded
  -> PickedUp
  -> InTransit
  -> DeliveredPendingConfirmation
  -> Released
```

- Only the business creates, funds, and requests eligible refunds.
- Only the assigned courier advances milestones.
- Only the customer or verifier releases payment.
- A funded delivery can be refunded after the pickup deadline if pickup never
  occurred.
- Picked-up or in-transit deliveries can be refunded after `refund_after`.
- Delivered, released, and refunded deliveries cannot be unilaterally refunded.

## Repository

```text
contracts/delivery-escrow/  Soroban contract and tests
web/                        Next.js application
scripts/                    Testnet deployment scripts
IMPLEMENTATION_PLAN.md      Complete architecture and roadmap
```

## Deferred Work

The MVP does not yet include a database-backed event indexer, object storage for
evidence files, notifications, passkey accounts, fee sponsorship, disputes,
partial milestone payouts, or mainnet operations. These remain documented in
`IMPLEMENTATION_PLAN.md`.
