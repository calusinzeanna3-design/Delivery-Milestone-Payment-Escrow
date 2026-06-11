# Delivery Milestone Payment Escrow - Implementation Plan

## 1. Purpose

Build a Stellar testnet application where a small business locks payment for a
courier and the escrow releases payment only after delivery milestones are
reported and final delivery is confirmed.

The core delivery lifecycle is:

```text
Created -> Funded -> PickedUp -> InTransit
        -> DeliveredPendingConfirmation -> Released
```

Refund paths terminate in `Refunded`. A future dispute path may terminate in
`ResolvedToBusiness` or `ResolvedToCourier`, but disputes are outside the first
MVP.

The required contract methods are:

- `create_delivery`
- `fund`
- `update_milestone`
- `release`
- `refund`

The Soroban contract is the source of truth for authorization, escrow balances,
milestones, release, and refunds. The application database is a query and
notification layer, not a payment authority.

## 2. MVP Scope

### Included

- Stellar testnet deployment.
- One supported payment asset configured at deployment.
- USDC-compatible payment through the Stellar Asset Contract (SAC) interface.
- Business, courier, customer, and optional verifier roles.
- Full payment escrowed in one funding transaction.
- Sequential milestones: picked up, in transit, and delivered.
- Courier reports milestones.
- Customer or designated verifier confirms delivery by calling `release`.
- Deadline-based refund before pickup or after failed delivery.
- On-chain events for all important lifecycle changes.
- Freighter wallet integration.
- Responsive business, courier, and confirmation interfaces.
- Contract unit tests and frontend checks.
- Testnet deployment scripts and demo seed workflow.

### Excluded From MVP

- Partial payment at each milestone.
- Split payments between multiple couriers.
- Fiat deposits and withdrawals through anchors.
- Automatic GPS or photo validation by an oracle.
- Arbitration and formal dispute resolution.
- Mainnet launch.
- Upgrade governance.
- Multi-token user selection.
- x402 or MPP payments.

These features should not influence the MVP contract unless the plan explicitly
reserves a compatible field or state.

## 3. Product Roles

| Role | Responsibilities | On-chain authority |
|---|---|---|
| Business | Creates and funds delivery | Create, fund, eligible refunds |
| Courier | Performs delivery | Update delivery milestones |
| Customer | Receives package | Release payment after delivery |
| Verifier | Optional independent confirmer | Release payment after delivery |
| Platform admin | Configures supported token and emergency policy | No routine delivery control |

The platform backend must never hold user secret keys or have unilateral access
to escrowed funds.

## 4. Core Policy Decisions

Implement these rules for the first version:

1. One delivery has one business, one courier, one customer, and zero or one
   verifier.
2. The business funds the full amount after creating the delivery.
3. Only the courier may report `PickedUp`, `InTransit`, and
   `DeliveredPendingConfirmation`.
4. Milestones must be reported in order.
5. The courier cannot release payment to itself.
6. The customer or configured verifier may call `release`.
7. Release is allowed only from `DeliveredPendingConfirmation`.
8. A business may refund a funded delivery after the pickup deadline if pickup
   was never reported.
9. A business may refund after the delivery/refund deadline if delivery was
   never reported.
10. A picked-up delivery cannot be refunded before its delivery timeout.
11. Released and refunded records are terminal and cannot be changed.
12. Funding, release, and refund transfer the exact configured amount.
13. The contract supports one allowlisted token address in the MVP.

Open policy questions should be answered before production:

- Whether a verifier takes precedence over the customer.
- Whether a customer can reject delivery and open a dispute.
- Whether payment auto-releases after a confirmation timeout.
- Who pays transaction fees for low-friction customer confirmation.

## 5. System Architecture

```text
Freighter Wallet / Future Passkey Wallet
                  |
                  v
          Next.js Web Application
          - role-based screens
          - transaction builder
          - evidence upload
          - contract reads
                  |
          +-------+--------+
          |                |
          v                v
    Stellar RPC       Application API
          |           - metadata records
          |           - evidence storage
          |           - event index
          |           - notifications
          v                |
   Soroban Escrow          v
       Contract         PostgreSQL
          |
          v
  Stellar Asset Contract
          |
          v
       USDC Asset
```

### Trust Boundaries

- Soroban controls funds and validates roles and state transitions.
- SAC performs token transfers.
- Wallets provide user authorization.
- The backend stores public application metadata and delivery evidence.
- Evidence storage does not determine payment by itself.
- The frontend is untrusted input and must not enforce rules that are absent
  from the contract.

## 6. Repository Target Structure

Replace the workshop example incrementally:

```text
contracts/
  delivery-escrow/
    Cargo.toml
    src/
      lib.rs
      storage.rs
      types.rs
      events.rs
      errors.rs
      test.rs

web/src/
  app/
    page.tsx
    deliveries/
      new/page.tsx
      [id]/page.tsx
    courier/page.tsx
    confirm/[id]/page.tsx
  components/
    delivery/
      CreateDeliveryForm.tsx
      DeliveryCard.tsx
      DeliveryTimeline.tsx
      FundDeliveryButton.tsx
      MilestoneActions.tsx
      ReleasePaymentButton.tsx
      RefundButton.tsx
      EvidenceUploader.tsx
  hooks/
    useWallet.ts
    useDelivery.ts
    useDeliveries.ts
  lib/
    stellar.ts
    contract.ts
    contract-values.ts
    transaction.ts
    token.ts
    evidence.ts
    errors.ts
  types/
    delivery.ts

scripts/
  deploy.ps1
  deploy.sh
```

Keep the existing wallet, signing, RPC, trustline, and transaction confirmation
helpers where they remain useful. Remove the savings-goal UI and contract only
after the escrow replacement is working.

## 7. Soroban Contract Design

### 7.1 Contract Configuration

Use constructor initialization if supported by the target protocol:

```rust
pub fn __constructor(
    env: Env,
    admin: Address,
    token: Address,
)
```

Store:

- `Admin`
- `Token`
- `NextDeliveryId`
- `ContractVersion`

Use instance storage for configuration. Prevent any second initialization if a
guarded `init` function is used instead.

### 7.2 Delivery Types

```rust
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeliveryStatus {
    Created,
    Funded,
    PickedUp,
    InTransit,
    DeliveredPendingConfirmation,
    Released,
    Refunded,
}

#[contracttype]
#[derive(Clone)]
pub struct Delivery {
    pub id: u64,
    pub business: Address,
    pub courier: Address,
    pub customer: Address,
    pub verifier: Option<Address>,
    pub token: Address,
    pub amount: i128,
    pub status: DeliveryStatus,
    pub created_at: u64,
    pub pickup_deadline: u64,
    pub delivery_deadline: u64,
    pub refund_after: u64,
    pub metadata_hash: BytesN<32>,
    pub latest_evidence_hash: Option<BytesN<32>>,
    pub funded_at: Option<u64>,
    pub released_at: Option<u64>,
    pub refunded_at: Option<u64>,
}
```

Store each delivery in persistent storage:

```rust
DataKey::Delivery(delivery_id)
```

Avoid on-chain arrays containing every delivery. Discover deliveries through
events and an off-chain index to avoid unbounded storage and iteration.

### 7.3 Contract Errors

Define stable custom errors:

```text
AlreadyInitialized
NotInitialized
DeliveryNotFound
InvalidAmount
InvalidAddress
InvalidDeadline
InvalidStatus
InvalidMilestone
Unauthorized
AlreadyFunded
NotFunded
NotRefundable
TokenMismatch
TransferFailed
ArithmeticError
```

The frontend maps each error to a clear user-facing message.

### 7.4 `create_delivery`

Proposed interface:

```rust
pub fn create_delivery(
    env: Env,
    business: Address,
    courier: Address,
    customer: Address,
    verifier: Option<Address>,
    amount: i128,
    pickup_deadline: u64,
    delivery_deadline: u64,
    refund_after: u64,
    metadata_hash: BytesN<32>,
) -> Result<u64, Error>
```

Validation:

- Require `business.require_auth()`.
- Require `amount > 0`.
- Require courier, customer, and business role separation.
- Require verifier to differ from courier if supplied.
- Require current time `< pickup_deadline < delivery_deadline <= refund_after`.
- Read token from contract configuration.
- Increment ID with checked arithmetic.
- Store status `Created`.
- Extend delivery TTL.
- Emit `delivery_created`.

Acceptance criteria:

- Authorized business receives a unique ID.
- Invalid amounts, deadlines, and role combinations fail.
- No token transfer occurs during creation.

### 7.5 `fund`

Proposed interface:

```rust
pub fn fund(
    env: Env,
    delivery_id: u64,
    business: Address,
) -> Result<(), Error>
```

Behavior:

- Require business authorization.
- Load the delivery.
- Verify the signer is the stored business.
- Require status `Created`.
- Transfer `amount` from business to the current contract using
  `soroban_sdk::token::Client`.
- Set status `Funded` and record `funded_at`.
- Save state and emit `delivery_funded`.

Acceptance criteria:

- Contract token balance increases by exactly the delivery amount.
- Duplicate funding fails.
- A different account cannot fund while impersonating the business.
- Failed token transfer leaves delivery status unchanged.

### 7.6 `update_milestone`

Use a milestone enum that excludes terminal payment states:

```rust
pub enum Milestone {
    PickedUp,
    InTransit,
    Delivered,
}
```

Proposed interface:

```rust
pub fn update_milestone(
    env: Env,
    delivery_id: u64,
    courier: Address,
    milestone: Milestone,
    evidence_hash: BytesN<32>,
) -> Result<(), Error>
```

Valid transitions:

| Current status | Milestone | New status |
|---|---|---|
| Funded | PickedUp | PickedUp |
| PickedUp | InTransit | InTransit |
| InTransit | Delivered | DeliveredPendingConfirmation |

Behavior:

- Require courier authorization.
- Verify the signer matches the stored courier.
- Reject skipped, repeated, reversed, or terminal transitions.
- Record the latest evidence hash.
- Save state, extend TTL, and emit `milestone_updated`.

Acceptance criteria:

- Only the courier can advance milestones.
- Every invalid transition fails without changing state.
- The evidence hash and resulting status are queryable.

### 7.7 `release`

Proposed interface:

```rust
pub fn release(
    env: Env,
    delivery_id: u64,
    confirmer: Address,
) -> Result<(), Error>
```

Behavior:

- Require confirmer authorization.
- Require status `DeliveredPendingConfirmation`.
- Require confirmer to equal the customer or configured verifier.
- Set terminal state as part of the same atomic invocation.
- Transfer the exact escrow amount from the contract to the courier.
- Record `released_at`.
- Emit `payment_released`.

Acceptance criteria:

- Courier receives exactly the escrow amount.
- Business, courier, and unrelated accounts cannot release.
- A second release fails.
- A transfer failure does not leave a successful terminal state.

### 7.8 `refund`

Proposed interface:

```rust
pub fn refund(
    env: Env,
    delivery_id: u64,
    business: Address,
) -> Result<(), Error>
```

MVP eligibility:

| Status | Refund condition |
|---|---|
| Created | Cancel without transfer, or use a separate cancel operation later |
| Funded | Current time is after pickup deadline |
| PickedUp | Current time is after refund-after deadline |
| InTransit | Current time is after refund-after deadline |
| DeliveredPendingConfirmation | Not refundable in MVP |
| Released | Never |
| Refunded | Never |

Behavior:

- Require business authorization.
- Verify signer matches stored business.
- Evaluate status and ledger timestamp.
- For a funded escrow, transfer the exact amount back to the business.
- Record `refunded_at`, save terminal state, and emit `payment_refunded`.

Important product decision:

The MVP does not permit a refund after the courier reports delivery. That case
requires dispute resolution rather than unilateral business control.

### 7.9 Read Methods

Add:

```rust
pub fn get_delivery(env: Env, delivery_id: u64) -> Result<Delivery, Error>
pub fn get_token(env: Env) -> Address
pub fn get_version(env: Env) -> u32
```

Do not add `get_all_deliveries`. Use events and an indexer for listings.

### 7.10 Events

Emit typed events:

- `DeliveryCreated`
- `DeliveryFunded`
- `MilestoneUpdated`
- `PaymentReleased`
- `PaymentRefunded`

Each event should include the delivery ID and the minimum fields required for
filtering. Avoid publishing private addresses, exact location, recipient name,
phone number, or raw delivery evidence beyond what is already required for
on-chain roles.

### 7.11 Storage and TTL

- Instance storage: admin, token, next ID, version.
- Persistent storage: individual delivery records.
- Extend TTL when a delivery is created, funded, updated, released, refunded, or
  read through a state-changing operation.
- Select an extension horizon longer than the maximum supported delivery and
  refund period.
- Document restoration procedures before mainnet.

### 7.12 Contract Invariants

Tests and review must enforce:

1. A delivery is funded at most once.
2. A funded delivery terminates through at most one release or refund.
3. Released plus refunded amount never exceeds funded amount.
4. Only the configured token enters or leaves escrow.
5. Status transitions follow the explicit state machine.
6. No actor can satisfy another actor's authorization.
7. Courier cannot confirm its own release.
8. Terminal states are immutable.
9. Every token transfer is for a positive exact amount.
10. IDs never collide.

## 8. Evidence and Metadata Design

Do not store delivery photos, addresses, signatures, phone numbers, or GPS logs
directly on-chain.

Create a canonical metadata document:

```json
{
  "schemaVersion": 1,
  "externalOrderId": "ORDER-123",
  "packageDescription": "Small parcel",
  "pickupReference": "private-record-id",
  "deliveryReference": "private-record-id",
  "termsVersion": "2026-06-11"
}
```

Workflow:

1. Serialize JSON with stable key ordering.
2. Hash the canonical bytes with SHA-256.
3. Pass the 32-byte hash to `create_delivery`.
4. Store the JSON in the application database.
5. Repeat the process for milestone evidence.
6. When displaying evidence, recompute and compare its hash to the on-chain
   value.

For the workshop MVP, local or database-backed uploads are acceptable. For a
production system, use encrypted object storage, signed URLs, retention rules,
and access logs.

## 9. Frontend Plan

### 9.1 Shared Stellar Layer

Refactor the existing contract helper into reusable operations:

- `buildCreateDeliveryXdr`
- `buildFundDeliveryXdr`
- `buildUpdateMilestoneXdr`
- `buildReleaseXdr`
- `buildRefundXdr`
- `readDelivery`
- `submitAndConfirmTransaction`
- `parseContractError`

Every state-changing operation must:

1. Load the source account from RPC.
2. Build the contract call.
3. Simulate the transaction.
4. Assemble resource and authorization data.
5. Ask the wallet to sign.
6. Submit with RPC.
7. Poll until success or failure.
8. Refresh contract state.

Use `bigint` for token base units. Do not convert escrow amounts through
JavaScript `number`.

### 9.2 Wallet and Network

- Continue with Freighter for MVP.
- Detect missing extension.
- Validate testnet network.
- Display connected address.
- Prevent submissions during network mismatch.
- Prevent duplicate button submissions.
- Preserve transaction hashes and link to an explorer.

Passkey wallets and fee sponsorship are a post-MVP onboarding improvement.

### 9.3 Business Workflow

Create delivery:

1. Connect wallet.
2. Enter courier, customer, optional verifier, amount, and deadlines.
3. Upload or enter metadata.
4. Review all terms.
5. Sign `create_delivery`.
6. Display the new delivery ID.
7. Check token balance and trustline.
8. Sign `fund`.
9. Display `Funded`.

Business dashboard:

- Created and waiting for funding.
- Active deliveries.
- Current milestone and deadlines.
- Escrow amount.
- Courier and confirmer addresses.
- Refund eligibility.
- Transaction and event timeline.

### 9.4 Courier Workflow

- Connect wallet.
- List deliveries assigned through the event index.
- Open a delivery.
- Upload milestone evidence.
- Review evidence hash.
- Sign the next valid milestone.
- See pending transaction confirmation.
- See whether final release has occurred.

The UI should show only the next valid action, but the contract remains
responsible for enforcing order.

### 9.5 Customer or Verifier Workflow

- Open `/confirm/[id]`.
- Connect the wallet expected by the delivery.
- Review delivery ID, business, courier, amount, and evidence summary.
- Verify status is `DeliveredPendingConfirmation`.
- Sign `release`.
- Display successful payment and transaction hash.

Do not present a release button to an address that is neither the customer nor
the verifier.

### 9.6 Refund Workflow

- Display deadline and current eligibility.
- Explain why a refund is or is not available.
- Require the business wallet.
- Sign `refund`.
- Refresh state and display the returned amount.

### 9.7 UI State Model

Each transaction button should expose:

```text
Idle -> Building -> Simulating -> AwaitingSignature
     -> Submitting -> Confirming -> Success | Failed
```

Failures must distinguish:

- Wallet not connected.
- Wrong network.
- User rejected signature.
- Insufficient XLM for fees.
- Insufficient token balance.
- Missing or unauthorized trustline.
- Contract authorization failure.
- Invalid state transition.
- Deadline not reached.
- RPC timeout.

## 10. Token and Trustline Plan

### Testnet

- Configure one verified testnet token SAC address in deployment settings.
- Display asset code and issuer in the UI.
- Check business balance before funding.
- Check courier trustline and authorization before release.
- Add a guided trustline action when needed.
- Validate the SAC address passed to the constructor.

### Production Readiness

- Verify issuer identity and `stellar.toml`.
- Review issuer authorization, revocation, and clawback flags.
- Decide whether clawback-enabled assets are accepted.
- Use a mainnet RPC provider rather than assuming a public testnet endpoint.
- Document how the contract behaves if a recipient trustline is frozen.

## 11. Backend and Indexing Plan

The first demo can read a known delivery by ID directly from the contract. A
usable multi-user application needs an event index.

### Minimal API Responsibilities

- Store off-chain delivery metadata.
- Store milestone evidence records.
- Map external order ID to on-chain delivery ID.
- Poll or stream contract events.
- Build role-based delivery lists.
- Send milestone, confirmation, release, and timeout notifications.

### Suggested Tables

```text
deliveries
  onchain_id
  contract_id
  external_order_id
  metadata_json
  metadata_hash
  created_tx_hash
  created_ledger

evidence
  delivery_id
  milestone
  object_key
  evidence_hash
  submitted_by
  submitted_tx_hash

contract_events
  event_id
  ledger
  tx_hash
  event_type
  delivery_id
  event_payload

indexer_cursors
  contract_id
  last_processed_ledger
```

### Indexer Requirements

- Use Stellar RPC `getEvents` for recent contract events.
- Persist a ledger cursor.
- Make event ingestion idempotent.
- Deduplicate by event identity.
- Handle service restarts.
- Reconcile indexed state with `get_delivery`.
- Plan an archival data source before depending on history older than the RPC
  retention window.

For the workshop MVP, this layer may be deferred and replaced with delivery ID
entry plus direct reads.

## 12. Testing Strategy

### 12.1 Contract Unit Tests

Creation:

- Valid delivery creation.
- Invalid amount.
- Past or unordered deadlines.
- Invalid role combinations.
- Unique sequential IDs.

Funding:

- Business funds successfully.
- Unauthorized fund attempt.
- Duplicate funding.
- Exact token balance movement.
- Insufficient balance.
- Token transfer failure is atomic.

Milestones:

- Each valid transition.
- Unauthorized courier.
- Skipped milestone.
- Repeated milestone.
- Reversed milestone.
- Update before funding.
- Update after terminal state.

Release:

- Customer release.
- Verifier release.
- Unrelated address rejected.
- Courier rejected.
- Release before delivery rejected.
- Duplicate release rejected.
- Exact courier balance movement.

Refund:

- Refund before pickup timeout rejected.
- Refund after pickup timeout succeeds from `Funded`.
- Refund after final timeout succeeds from active non-delivered states.
- Non-business refund rejected.
- Delivered-pending refund rejected.
- Released refund rejected.
- Duplicate refund rejected.

Storage and events:

- Delivery data persists.
- TTL is extended.
- Correct event emitted for each action.
- No event emitted for failed calls.

### 12.2 Property and Invariant Tests

- Generate action sequences and assert terminal-state immutability.
- Assert contract outflows never exceed recorded funded amounts.
- Assert status never moves backward.
- Assert unauthorized addresses cannot change state.
- Assert each ID resolves to only one immutable role assignment.

### 12.3 Frontend Tests

- Amount conversion to and from token base units.
- Contract argument encoding.
- Contract result decoding.
- Error mapping.
- Network mismatch handling.
- Transaction status reducer.
- Role-based button visibility.
- Deadline and refund eligibility display.

### 12.4 Integration Tests

On a local network or testnet:

1. Create test accounts for all roles.
2. Fund XLM for fees.
3. Establish required token trustlines.
4. Give the business test tokens.
5. Deploy the contract.
6. Create and fund delivery.
7. Submit all milestones.
8. Confirm and release.
9. Verify final balances and events.
10. Run a separate timed refund scenario.

## 13. Security Review Checklist

- Every sensitive method calls `require_auth`.
- Authorization uses the stored role, not caller-supplied trust.
- Token contract address is fixed or allowlisted.
- All public inputs are validated.
- Arithmetic uses checked operations where overflow is possible.
- Cross-contract transfer failures remain atomic.
- No unbounded loops exist.
- No plaintext private delivery data is emitted.
- Terminal states cannot change.
- Refund deadlines cannot be bypassed.
- Courier cannot release its own payment.
- Duplicate funding, release, and refund are blocked.
- Persistent TTL is managed.
- Contract errors are deterministic.
- Frontend simulations are not treated as authorization.
- Backend credentials cannot transfer escrow funds.
- Production admin keys use multisig or a secured smart account.

Before mainnet, run a dedicated contract audit and static detectors for missing
authorization, unchecked token transfers, storage misuse, and TTL errors.

## 14. Deployment and Configuration

### Environment Variables

```text
NEXT_PUBLIC_STELLAR_NETWORK=testnet
NEXT_PUBLIC_STELLAR_RPC_URL=https://soroban-testnet.stellar.org
NEXT_PUBLIC_STELLAR_HORIZON_URL=https://horizon-testnet.stellar.org
NEXT_PUBLIC_ESCROW_CONTRACT_ID=
NEXT_PUBLIC_PAYMENT_TOKEN_CONTRACT_ID=
NEXT_PUBLIC_PAYMENT_ASSET_CODE=USDC
NEXT_PUBLIC_PAYMENT_ASSET_ISSUER=
```

Server-only variables for later phases:

```text
DATABASE_URL=
OBJECT_STORAGE_BUCKET=
OBJECT_STORAGE_ACCESS_KEY=
OBJECT_STORAGE_SECRET_KEY=
INDEXER_START_LEDGER=
```

### Deployment Script Changes

Update `scripts/deploy.ps1` and `scripts/deploy.sh` to:

1. Build `delivery-escrow`.
2. Optimize and verify the WASM.
3. Resolve the selected asset's SAC address.
4. Deploy with admin and token constructor arguments.
5. Write the contract ID and token ID to `web/.env.local`.
6. Print deployment transaction hashes.
7. Avoid writing secret keys into the repository.

### CI Gates

Add automation for:

- `cargo fmt --check`
- `cargo clippy`
- `cargo test`
- Soroban WASM build
- `npm ci`
- `npm run lint`
- `npm run build`

## 15. Delivery Phases

### Phase 0 - Product and Protocol Freeze

Tasks:

- Confirm role definitions.
- Confirm refund and timeout policy.
- Select the testnet token.
- Confirm token decimals and trustline behavior.
- Define evidence schema and privacy rules.
- Record decisions in `IDEA.md`.

Definition of done:

- No unresolved rule affects contract authorization or fund ownership.

### Phase 1 - Contract Skeleton

Tasks:

- Add `contracts/delivery-escrow`.
- Define configuration, statuses, milestones, delivery type, keys, and errors.
- Implement constructor or guarded initialization.
- Implement `create_delivery` and `get_delivery`.
- Add typed creation event.

Definition of done:

- Contract builds.
- Creation validation and ID tests pass.

### Phase 2 - Escrow Transfers

Tasks:

- Add SAC token client.
- Implement `fund`.
- Implement `release`.
- Implement `refund`.
- Add transfer events.
- Test exact balances and failure atomicity.

Definition of done:

- Unit tests prove funds cannot be duplicated, overpaid, or claimed twice.

### Phase 3 - Milestone State Machine

Tasks:

- Implement `update_milestone`.
- Enforce ordered transitions.
- Store evidence hashes.
- Add milestone events.
- Complete negative authorization and transition tests.

Definition of done:

- Every valid and invalid state transition is covered by tests.

### Phase 4 - Testnet Deployment

Tasks:

- Replace deployment scripts.
- Deploy the token-compatible escrow contract.
- Save public IDs to frontend configuration.
- Run CLI-based create, fund, milestone, release, and refund smoke tests.

Definition of done:

- Both release and refund scenarios complete successfully on testnet.

### Phase 5 - Frontend Stellar Integration

Tasks:

- Replace savings-goal contract helpers.
- Add contract value encoders and decoders.
- Add common simulate, assemble, sign, submit, and poll helper.
- Add error mapping.
- Retain and harden Freighter network checks.

Definition of done:

- All five required methods can be invoked from typed frontend functions.

### Phase 6 - Role Workflows

Tasks:

- Build business creation and funding pages.
- Build delivery detail and timeline.
- Build courier milestone actions.
- Build customer/verifier release page.
- Build refund eligibility and action.

Definition of done:

- A user can complete the full happy path without CLI use.

### Phase 7 - Evidence and Operational UX

Tasks:

- Add metadata and evidence hashing.
- Add evidence upload storage.
- Display transaction hashes and confirmation states.
- Add notification hooks.
- Add loading, retry, and clear error experiences.

Definition of done:

- Evidence shown in the app can be verified against its on-chain hash.

### Phase 8 - Indexing and Dashboards

Tasks:

- Implement event ingestion.
- Persist cursor and deduplicate events.
- Build delivery lists by business, courier, customer, and verifier.
- Reconcile index state against contract reads.

Definition of done:

- Dashboards recover correctly after indexer restart and show on-chain state.

### Phase 9 - Hardening and Demo Release

Tasks:

- Run full security checklist.
- Run contract, frontend, and integration tests.
- Verify fresh-clone setup.
- Update `README.md` and `IDEA.md`.
- Prepare deterministic demo accounts and two demo scenarios.
- Record known limitations.

Definition of done:

- A fresh testnet deployment completes the happy path and refund path from the
  documented instructions.

## 16. Suggested Work Packages

Keep pull requests small enough to review:

1. `contract: add delivery types, storage, and creation`
2. `contract: add SAC funding and release`
3. `contract: add milestones and refunds`
4. `contract: complete authorization and invariant tests`
5. `scripts: deploy delivery escrow to testnet`
6. `web: add typed escrow contract client`
7. `web: add business create and fund flow`
8. `web: add courier milestone flow`
9. `web: add confirmation and refund flows`
10. `app: add evidence hashing and event timeline`
11. `backend: add event index and role dashboards`
12. `docs: finalize setup, architecture, and demo guide`

## 17. MVP Acceptance Test

The MVP is complete when this scenario works on testnet:

1. Business connects a wallet with XLM, payment token balance, and trustline.
2. Business creates a delivery with courier, customer, verifier, amount, and
   deadlines.
3. Business funds the delivery.
4. Contract holds the exact payment amount.
5. Courier reports pickup with an evidence hash.
6. Courier reports in transit with an evidence hash.
7. Courier reports delivered with an evidence hash.
8. Customer or verifier confirms by signing `release`.
9. Courier receives the exact amount.
10. A second release and any refund fail.
11. All lifecycle events are visible in the application.

A second acceptance scenario must prove:

1. Business creates and funds another delivery.
2. Courier does not report pickup.
3. Refund is rejected before the deadline.
4. Refund succeeds after the configured deadline.
5. Business receives the exact amount.
6. Any later milestone or release fails.

## 18. Post-MVP Roadmap

Add only after the MVP invariants are stable:

- Dispute opening and arbitrator resolution.
- Mutual cancellation before pickup.
- Auto-release after a customer confirmation window.
- Partial milestone payouts.
- Platform fees and courier fee splits.
- Passkey smart accounts.
- Sponsored fees through a relayer.
- SMS or email confirmation links.
- Multiple payment assets through an allowlist.
- Anchor integration for fiat on/off ramps.
- x402-paid external verification APIs.
- Machine-submitted milestones from trusted scanners or courier systems.
- Mainnet deployment, monitoring, incident response, and formal audit.

## 19. Immediate Execution Order

Start with:

1. Finalize refund and confirmation policy.
2. Create `contracts/delivery-escrow`.
3. Implement and test the complete state machine without token transfers.
4. Add SAC funding, release, and refund with balance tests.
5. Deploy and smoke-test through Stellar CLI.
6. Replace the savings-goal frontend client.
7. Build the business, courier, and confirmer happy path.
8. Add evidence storage and indexing after the on-chain flow is reliable.

This order isolates contract correctness from frontend complexity and ensures
the escrow rules are proven before application polish depends on them.
