# Delivery Milestone Payment Escrow

## Idea

- **Track:** Financial Inclusion / Social Impact / Open
- **One-liner:** Small businesses lock courier payment in Stellar escrow and
  release it only after delivery milestones and final confirmation.

## Problem

Small businesses and independent couriers often rely on informal payment
agreements. Couriers risk completing work without payment, while businesses
risk paying before delivery is complete. Existing cash and bank-transfer flows
do not provide a neutral, programmable escrow with an auditable delivery
timeline.

## How It Uses Stellar

- Soroban enforces delivery roles, milestones, release, and refunds.
- The Stellar Asset Contract holds and transfers the escrowed asset.
- Freighter signs every role-authorized state change.
- Stellar RPC simulates, submits, confirms, and reads contract transactions.
- Contract events provide the basis for future delivery dashboards and
  notifications.

Stellar is the payment and trust layer rather than a cosmetic integration.

## What Works

- [x] Connect Freighter on testnet.
- [x] Create a delivery.
- [x] Fund escrow with a Stellar asset.
- [x] Report picked up, in transit, and delivered.
- [x] Release payment through customer confirmation.
- [x] Execute deadline-based refunds.
- [x] Verify exact balance movement and terminal state on testnet.
- [x] Hash private metadata and evidence before writing commitments on-chain.

## Testnet

- Escrow:
  `CBC4QO34G3CUYJCETX34EKCBY2AIXSY3Y2ANRQQ75DKHXTXEFVYHPTLO`
- Native XLM SAC:
  `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`

## Setup

```powershell
cargo test -p delivery-escrow

cd web
npm.cmd ci
npm.cmd run dev
```

Deploy a new instance:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass `
  -File scripts\deploy.ps1 `
  -Identity delivery-escrow-demo `
  -Asset native
```

## Remaining Product Work

- Event index and role-based delivery lists.
- Encrypted evidence file storage.
- Notifications and confirmation links.
- Dispute and arbitration workflow.
- Passkey onboarding and sponsored fees.
- USDC mainnet asset review and production RPC configuration.
