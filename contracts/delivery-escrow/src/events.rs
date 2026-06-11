use soroban_sdk::{symbol_short, Address, BytesN, Env};

use crate::types::{DeliveryStatus, Milestone};

pub fn delivery_created(
    env: &Env,
    delivery_id: u64,
    business: &Address,
    courier: &Address,
    amount: i128,
) {
    env.events().publish(
        (symbol_short!("created"), delivery_id),
        (business.clone(), courier.clone(), amount),
    );
}

pub fn delivery_funded(env: &Env, delivery_id: u64, business: &Address, amount: i128) {
    env.events().publish(
        (symbol_short!("funded"), delivery_id),
        (business.clone(), amount),
    );
}

pub fn milestone_updated(
    env: &Env,
    delivery_id: u64,
    courier: &Address,
    milestone: Milestone,
    status: DeliveryStatus,
    evidence_hash: &BytesN<32>,
) {
    env.events().publish(
        (symbol_short!("milestone"), delivery_id),
        (courier.clone(), milestone, status, evidence_hash.clone()),
    );
}

pub fn payment_released(
    env: &Env,
    delivery_id: u64,
    confirmer: &Address,
    courier: &Address,
    amount: i128,
) {
    env.events().publish(
        (symbol_short!("released"), delivery_id),
        (confirmer.clone(), courier.clone(), amount),
    );
}

pub fn payment_refunded(env: &Env, delivery_id: u64, business: &Address, amount: i128) {
    env.events().publish(
        (symbol_short!("refunded"), delivery_id),
        (business.clone(), amount),
    );
}
