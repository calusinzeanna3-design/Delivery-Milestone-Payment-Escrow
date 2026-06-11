use super::*;
use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger as _},
    token::{Client as TokenClient, StellarAssetClient},
    Address, BytesN, Env,
};

const START_TIME: u64 = 1_000;
const AMOUNT: i128 = 500_000;

#[derive(Clone)]
struct Accounts {
    admin: Address,
    business: Address,
    courier: Address,
    customer: Address,
    verifier: Address,
    outsider: Address,
}

struct TestContext {
    env: Env,
    contract_id: Address,
    token_id: Address,
    accounts: Accounts,
}

fn setup() -> TestContext {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(START_TIME);

    let accounts = Accounts {
        admin: Address::generate(&env),
        business: Address::generate(&env),
        courier: Address::generate(&env),
        customer: Address::generate(&env),
        verifier: Address::generate(&env),
        outsider: Address::generate(&env),
    };

    let token_id = env
        .register_stellar_asset_contract_v2(accounts.admin.clone())
        .address();
    let contract_id = env.register(
        DeliveryEscrowContract,
        (accounts.admin.clone(), token_id.clone()),
    );

    TestContext {
        env,
        contract_id,
        token_id,
        accounts,
    }
}

fn escrow_client(ctx: &TestContext) -> DeliveryEscrowContractClient<'_> {
    DeliveryEscrowContractClient::new(&ctx.env, &ctx.contract_id)
}

fn token_client(ctx: &TestContext) -> TokenClient<'_> {
    TokenClient::new(&ctx.env, &ctx.token_id)
}

fn mint(ctx: &TestContext, address: &Address, amount: i128) {
    StellarAssetClient::new(&ctx.env, &ctx.token_id).mint(address, &amount);
}

fn hash(env: &Env, marker: u8) -> BytesN<32> {
    BytesN::from_array(env, &[marker; 32])
}

fn create_delivery(ctx: &TestContext, verifier: Option<Address>, amount: i128) -> u64 {
    escrow_client(ctx).create_delivery(
        &ctx.accounts.business,
        &ctx.accounts.courier,
        &ctx.accounts.customer,
        &verifier,
        &amount,
        &(START_TIME + 100),
        &(START_TIME + 200),
        &(START_TIME + 300),
        &hash(&ctx.env, 1),
    )
}

fn create_and_fund(ctx: &TestContext, verifier: Option<Address>) -> u64 {
    mint(ctx, &ctx.accounts.business, AMOUNT);
    let delivery_id = create_delivery(ctx, verifier, AMOUNT);
    escrow_client(ctx).fund(&delivery_id, &ctx.accounts.business);
    delivery_id
}

fn advance_to_delivered(ctx: &TestContext, delivery_id: u64) {
    let client = escrow_client(ctx);
    client.update_milestone(
        &delivery_id,
        &ctx.accounts.courier,
        &Milestone::PickedUp,
        &hash(&ctx.env, 2),
    );
    client.update_milestone(
        &delivery_id,
        &ctx.accounts.courier,
        &Milestone::InTransit,
        &hash(&ctx.env, 3),
    );
    client.update_milestone(
        &delivery_id,
        &ctx.accounts.courier,
        &Milestone::Delivered,
        &hash(&ctx.env, 4),
    );
}

#[test]
fn constructor_exposes_config() {
    let ctx = setup();
    let client = escrow_client(&ctx);

    assert_eq!(client.get_token(), ctx.token_id);
    assert_eq!(client.get_version(), 1);
}

#[test]
fn creates_delivery_with_unique_ids_and_expected_state() {
    let ctx = setup();
    let first = create_delivery(&ctx, Some(ctx.accounts.verifier.clone()), AMOUNT);
    let second = create_delivery(&ctx, None, AMOUNT + 1);

    assert_eq!(first, 1);
    assert_eq!(second, 2);

    let delivery = escrow_client(&ctx).get_delivery(&first);
    assert_eq!(delivery.business, ctx.accounts.business);
    assert_eq!(delivery.courier, ctx.accounts.courier);
    assert_eq!(delivery.customer, ctx.accounts.customer);
    assert_eq!(delivery.verifier, Some(ctx.accounts.verifier.clone()));
    assert_eq!(delivery.amount, AMOUNT);
    assert_eq!(delivery.status, DeliveryStatus::Created);
    assert_eq!(delivery.latest_evidence_hash, None);
}

#[test]
fn rejects_invalid_creation_inputs() {
    let ctx = setup();
    let client = escrow_client(&ctx);

    assert_eq!(
        client.try_create_delivery(
            &ctx.accounts.business,
            &ctx.accounts.courier,
            &ctx.accounts.customer,
            &None,
            &0,
            &(START_TIME + 100),
            &(START_TIME + 200),
            &(START_TIME + 300),
            &hash(&ctx.env, 1),
        ),
        Err(Ok(Error::InvalidAmount))
    );

    assert_eq!(
        client.try_create_delivery(
            &ctx.accounts.business,
            &ctx.accounts.business,
            &ctx.accounts.customer,
            &None,
            &AMOUNT,
            &(START_TIME + 100),
            &(START_TIME + 200),
            &(START_TIME + 300),
            &hash(&ctx.env, 1),
        ),
        Err(Ok(Error::InvalidAddress))
    );

    assert_eq!(
        client.try_create_delivery(
            &ctx.accounts.business,
            &ctx.accounts.courier,
            &ctx.accounts.customer,
            &None,
            &AMOUNT,
            &START_TIME,
            &(START_TIME + 200),
            &(START_TIME + 300),
            &hash(&ctx.env, 1),
        ),
        Err(Ok(Error::InvalidDeadline))
    );
}

#[test]
fn funding_moves_exact_tokens_into_escrow() {
    let ctx = setup();
    mint(&ctx, &ctx.accounts.business, AMOUNT);
    let delivery_id = create_delivery(&ctx, None, AMOUNT);

    escrow_client(&ctx).fund(&delivery_id, &ctx.accounts.business);

    assert_eq!(token_client(&ctx).balance(&ctx.accounts.business), 0);
    assert_eq!(token_client(&ctx).balance(&ctx.contract_id), AMOUNT);
    let delivery = escrow_client(&ctx).get_delivery(&delivery_id);
    assert_eq!(delivery.status, DeliveryStatus::Funded);
    assert_eq!(delivery.funded_at, Some(START_TIME));
}

#[test]
fn funding_rejects_wrong_business_and_duplicate_funding() {
    let ctx = setup();
    mint(&ctx, &ctx.accounts.business, AMOUNT);
    let delivery_id = create_delivery(&ctx, None, AMOUNT);
    let client = escrow_client(&ctx);

    assert_eq!(
        client.try_fund(&delivery_id, &ctx.accounts.outsider),
        Err(Ok(Error::Unauthorized))
    );

    client.fund(&delivery_id, &ctx.accounts.business);
    assert_eq!(
        client.try_fund(&delivery_id, &ctx.accounts.business),
        Err(Ok(Error::InvalidStatus))
    );
}

#[test]
fn failed_token_transfer_does_not_mark_delivery_funded() {
    let ctx = setup();
    let delivery_id = create_delivery(&ctx, None, AMOUNT);

    assert!(escrow_client(&ctx)
        .try_fund(&delivery_id, &ctx.accounts.business)
        .is_err());
    assert_eq!(
        escrow_client(&ctx).get_delivery(&delivery_id).status,
        DeliveryStatus::Created
    );
    assert_eq!(token_client(&ctx).balance(&ctx.contract_id), 0);
}

#[test]
fn courier_advances_milestones_in_order() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, None);
    let client = escrow_client(&ctx);

    client.update_milestone(
        &delivery_id,
        &ctx.accounts.courier,
        &Milestone::PickedUp,
        &hash(&ctx.env, 2),
    );
    assert_eq!(
        client.get_delivery(&delivery_id).status,
        DeliveryStatus::PickedUp
    );

    client.update_milestone(
        &delivery_id,
        &ctx.accounts.courier,
        &Milestone::InTransit,
        &hash(&ctx.env, 3),
    );
    assert_eq!(
        client.get_delivery(&delivery_id).status,
        DeliveryStatus::InTransit
    );

    let delivered_hash = hash(&ctx.env, 4);
    client.update_milestone(
        &delivery_id,
        &ctx.accounts.courier,
        &Milestone::Delivered,
        &delivered_hash,
    );
    let delivery = client.get_delivery(&delivery_id);
    assert_eq!(
        delivery.status,
        DeliveryStatus::DeliveredPendingConfirmation
    );
    assert_eq!(delivery.latest_evidence_hash, Some(delivered_hash));
}

#[test]
fn milestone_updates_reject_wrong_actor_and_invalid_order() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, None);
    let client = escrow_client(&ctx);

    assert_eq!(
        client.try_update_milestone(
            &delivery_id,
            &ctx.accounts.outsider,
            &Milestone::PickedUp,
            &hash(&ctx.env, 2),
        ),
        Err(Ok(Error::Unauthorized))
    );
    assert_eq!(
        client.try_update_milestone(
            &delivery_id,
            &ctx.accounts.courier,
            &Milestone::InTransit,
            &hash(&ctx.env, 3),
        ),
        Err(Ok(Error::InvalidMilestone))
    );
    assert_eq!(
        client.get_delivery(&delivery_id).status,
        DeliveryStatus::Funded
    );
}

#[test]
fn customer_release_pays_courier_and_is_terminal() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, Some(ctx.accounts.verifier.clone()));
    advance_to_delivered(&ctx, delivery_id);

    let client = escrow_client(&ctx);
    client.release(&delivery_id, &ctx.accounts.customer);

    assert_eq!(token_client(&ctx).balance(&ctx.contract_id), 0);
    assert_eq!(token_client(&ctx).balance(&ctx.accounts.courier), AMOUNT);
    assert_eq!(
        client.get_delivery(&delivery_id).status,
        DeliveryStatus::Released
    );
    assert_eq!(
        client.try_release(&delivery_id, &ctx.accounts.verifier),
        Err(Ok(Error::InvalidStatus))
    );
    assert_eq!(
        client.try_refund(&delivery_id, &ctx.accounts.business),
        Err(Ok(Error::NotRefundable))
    );
}

#[test]
fn verifier_can_release_but_unrelated_account_cannot() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, Some(ctx.accounts.verifier.clone()));
    advance_to_delivered(&ctx, delivery_id);
    let client = escrow_client(&ctx);

    assert_eq!(
        client.try_release(&delivery_id, &ctx.accounts.outsider),
        Err(Ok(Error::Unauthorized))
    );
    client.release(&delivery_id, &ctx.accounts.verifier);

    assert_eq!(token_client(&ctx).balance(&ctx.accounts.courier), AMOUNT);
}

#[test]
fn release_before_delivery_is_rejected() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, None);

    assert_eq!(
        escrow_client(&ctx).try_release(&delivery_id, &ctx.accounts.customer),
        Err(Ok(Error::InvalidStatus))
    );
}

#[test]
fn unfunded_delivery_can_be_cancelled_by_business() {
    let ctx = setup();
    let delivery_id = create_delivery(&ctx, None, AMOUNT);

    escrow_client(&ctx).refund(&delivery_id, &ctx.accounts.business);

    let delivery = escrow_client(&ctx).get_delivery(&delivery_id);
    assert_eq!(delivery.status, DeliveryStatus::Refunded);
    assert_eq!(token_client(&ctx).balance(&ctx.contract_id), 0);
}

#[test]
fn funded_delivery_refunds_only_after_pickup_deadline() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, None);
    let client = escrow_client(&ctx);

    assert_eq!(
        client.try_refund(&delivery_id, &ctx.accounts.business),
        Err(Ok(Error::NotRefundable))
    );

    ctx.env.ledger().set_timestamp(START_TIME + 100);
    client.refund(&delivery_id, &ctx.accounts.business);

    assert_eq!(token_client(&ctx).balance(&ctx.accounts.business), AMOUNT);
    assert_eq!(token_client(&ctx).balance(&ctx.contract_id), 0);
    assert_eq!(
        client.get_delivery(&delivery_id).status,
        DeliveryStatus::Refunded
    );
}

#[test]
fn active_delivery_refunds_only_after_final_timeout() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, None);
    let client = escrow_client(&ctx);
    client.update_milestone(
        &delivery_id,
        &ctx.accounts.courier,
        &Milestone::PickedUp,
        &hash(&ctx.env, 2),
    );

    ctx.env.ledger().set_timestamp(START_TIME + 299);
    assert_eq!(
        client.try_refund(&delivery_id, &ctx.accounts.business),
        Err(Ok(Error::NotRefundable))
    );

    ctx.env.ledger().set_timestamp(START_TIME + 300);
    client.refund(&delivery_id, &ctx.accounts.business);
    assert_eq!(token_client(&ctx).balance(&ctx.accounts.business), AMOUNT);
}

#[test]
fn delivered_pending_confirmation_cannot_be_unilaterally_refunded() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, None);
    advance_to_delivered(&ctx, delivery_id);
    ctx.env.ledger().set_timestamp(START_TIME + 1_000);

    assert_eq!(
        escrow_client(&ctx).try_refund(&delivery_id, &ctx.accounts.business),
        Err(Ok(Error::NotRefundable))
    );
}

#[test]
fn refund_rejects_non_business_and_duplicate_attempt() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, None);
    ctx.env.ledger().set_timestamp(START_TIME + 100);
    let client = escrow_client(&ctx);

    assert_eq!(
        client.try_refund(&delivery_id, &ctx.accounts.outsider),
        Err(Ok(Error::Unauthorized))
    );
    client.refund(&delivery_id, &ctx.accounts.business);
    assert_eq!(
        client.try_refund(&delivery_id, &ctx.accounts.business),
        Err(Ok(Error::NotRefundable))
    );
}

#[test]
fn successful_action_emits_event() {
    let ctx = setup();
    let delivery_id = create_and_fund(&ctx, None);
    escrow_client(&ctx).update_milestone(
        &delivery_id,
        &ctx.accounts.courier,
        &Milestone::PickedUp,
        &hash(&ctx.env, 2),
    );

    assert_eq!(ctx.env.events().all().len(), 1);
}
