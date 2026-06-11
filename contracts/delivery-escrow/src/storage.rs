use soroban_sdk::{contracttype, Address, Env};

use crate::{errors::Error, types::Delivery};

const INSTANCE_TTL_THRESHOLD: u32 = 120_000;
const INSTANCE_TTL_EXTEND_TO: u32 = 535_000;
const DELIVERY_TTL_THRESHOLD: u32 = 120_000;
const DELIVERY_TTL_EXTEND_TO: u32 = 535_000;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Token,
    NextDeliveryId,
    Version,
    Delivery(u64),
}

pub fn is_initialized(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::Admin)
}

pub fn set_config(env: &Env, admin: &Address, token: &Address) {
    env.storage().instance().set(&DataKey::Admin, admin);
    env.storage().instance().set(&DataKey::Token, token);
    env.storage()
        .instance()
        .set(&DataKey::NextDeliveryId, &1u64);
    env.storage().instance().set(&DataKey::Version, &1u32);
    bump_instance_ttl(env);
}

pub fn require_initialized(env: &Env) -> Result<(), Error> {
    if !is_initialized(env) {
        return Err(Error::NotInitialized);
    }
    Ok(())
}

pub fn token(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Token)
        .ok_or(Error::NotInitialized)
}

pub fn version(env: &Env) -> Result<u32, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Version)
        .ok_or(Error::NotInitialized)
}

pub fn take_next_delivery_id(env: &Env) -> Result<u64, Error> {
    let id: u64 = env
        .storage()
        .instance()
        .get(&DataKey::NextDeliveryId)
        .ok_or(Error::NotInitialized)?;
    let next = id.checked_add(1).ok_or(Error::ArithmeticError)?;
    env.storage()
        .instance()
        .set(&DataKey::NextDeliveryId, &next);
    bump_instance_ttl(env);
    Ok(id)
}

pub fn get_delivery(env: &Env, delivery_id: u64) -> Result<Delivery, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Delivery(delivery_id))
        .ok_or(Error::DeliveryNotFound)
}

pub fn set_delivery(env: &Env, delivery: &Delivery) {
    let key = DataKey::Delivery(delivery.id);
    env.storage().persistent().set(&key, delivery);
    env.storage()
        .persistent()
        .extend_ttl(&key, DELIVERY_TTL_THRESHOLD, DELIVERY_TTL_EXTEND_TO);
    bump_instance_ttl(env);
}

fn bump_instance_ttl(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_EXTEND_TO);
}
