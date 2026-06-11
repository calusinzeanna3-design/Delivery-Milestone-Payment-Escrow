#![no_std]
#![allow(clippy::too_many_arguments)]

mod errors;
mod events;
mod storage;
mod types;

pub use errors::Error;
pub use types::{Delivery, DeliveryStatus, Milestone};

use soroban_sdk::{contract, contractimpl, panic_with_error, token, Address, BytesN, Env};

#[contract]
pub struct DeliveryEscrowContract;

#[contractimpl]
impl DeliveryEscrowContract {
    pub fn __constructor(env: Env, admin: Address, token: Address) {
        admin.require_auth();
        if admin == token {
            panic_with_error!(&env, Error::InvalidAddress);
        }

        storage::set_config(&env, &admin, &token);
    }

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
    ) -> Result<u64, Error> {
        storage::require_initialized(&env)?;
        business.require_auth();

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if business == courier || business == customer || courier == customer {
            return Err(Error::InvalidAddress);
        }
        if let Some(ref verifier_address) = verifier {
            if *verifier_address == courier || *verifier_address == business {
                return Err(Error::InvalidAddress);
            }
        }

        let now = env.ledger().timestamp();
        if now >= pickup_deadline
            || pickup_deadline >= delivery_deadline
            || delivery_deadline > refund_after
        {
            return Err(Error::InvalidDeadline);
        }

        let delivery_id = storage::take_next_delivery_id(&env)?;
        let delivery = Delivery {
            id: delivery_id,
            business: business.clone(),
            courier: courier.clone(),
            customer,
            verifier,
            token: storage::token(&env)?,
            amount,
            status: DeliveryStatus::Created,
            created_at: now,
            pickup_deadline,
            delivery_deadline,
            refund_after,
            metadata_hash,
            latest_evidence_hash: None,
            funded_at: None,
            released_at: None,
            refunded_at: None,
        };

        storage::set_delivery(&env, &delivery);
        events::delivery_created(&env, delivery_id, &business, &courier, amount);
        Ok(delivery_id)
    }

    pub fn fund(env: Env, delivery_id: u64, business: Address) -> Result<(), Error> {
        storage::require_initialized(&env)?;
        business.require_auth();

        let mut delivery = storage::get_delivery(&env, delivery_id)?;
        if business != delivery.business {
            return Err(Error::Unauthorized);
        }
        if delivery.status != DeliveryStatus::Created {
            return Err(Error::InvalidStatus);
        }

        let token_client = token::Client::new(&env, &delivery.token);
        token_client.transfer(&business, &env.current_contract_address(), &delivery.amount);

        delivery.status = DeliveryStatus::Funded;
        delivery.funded_at = Some(env.ledger().timestamp());
        storage::set_delivery(&env, &delivery);
        events::delivery_funded(&env, delivery_id, &business, delivery.amount);
        Ok(())
    }

    pub fn update_milestone(
        env: Env,
        delivery_id: u64,
        courier: Address,
        milestone: Milestone,
        evidence_hash: BytesN<32>,
    ) -> Result<(), Error> {
        storage::require_initialized(&env)?;
        courier.require_auth();

        let mut delivery = storage::get_delivery(&env, delivery_id)?;
        if courier != delivery.courier {
            return Err(Error::Unauthorized);
        }

        delivery.status = match (delivery.status, milestone) {
            (DeliveryStatus::Funded, Milestone::PickedUp) => DeliveryStatus::PickedUp,
            (DeliveryStatus::PickedUp, Milestone::InTransit) => DeliveryStatus::InTransit,
            (DeliveryStatus::InTransit, Milestone::Delivered) => {
                DeliveryStatus::DeliveredPendingConfirmation
            }
            _ => return Err(Error::InvalidMilestone),
        };
        delivery.latest_evidence_hash = Some(evidence_hash.clone());

        storage::set_delivery(&env, &delivery);
        events::milestone_updated(
            &env,
            delivery_id,
            &courier,
            milestone,
            delivery.status,
            &evidence_hash,
        );
        Ok(())
    }

    pub fn release(env: Env, delivery_id: u64, confirmer: Address) -> Result<(), Error> {
        storage::require_initialized(&env)?;
        confirmer.require_auth();

        let mut delivery = storage::get_delivery(&env, delivery_id)?;
        if delivery.status != DeliveryStatus::DeliveredPendingConfirmation {
            return Err(Error::InvalidStatus);
        }

        let is_customer = confirmer == delivery.customer;
        let is_verifier = delivery
            .verifier
            .as_ref()
            .map(|verifier| confirmer == *verifier)
            .unwrap_or(false);
        if !is_customer && !is_verifier {
            return Err(Error::Unauthorized);
        }

        let token_client = token::Client::new(&env, &delivery.token);
        token_client.transfer(
            &env.current_contract_address(),
            &delivery.courier,
            &delivery.amount,
        );

        delivery.status = DeliveryStatus::Released;
        delivery.released_at = Some(env.ledger().timestamp());
        storage::set_delivery(&env, &delivery);
        events::payment_released(
            &env,
            delivery_id,
            &confirmer,
            &delivery.courier,
            delivery.amount,
        );
        Ok(())
    }

    pub fn refund(env: Env, delivery_id: u64, business: Address) -> Result<(), Error> {
        storage::require_initialized(&env)?;
        business.require_auth();

        let mut delivery = storage::get_delivery(&env, delivery_id)?;
        if business != delivery.business {
            return Err(Error::Unauthorized);
        }

        let now = env.ledger().timestamp();
        let has_escrow = match delivery.status {
            DeliveryStatus::Created => false,
            DeliveryStatus::Funded if now >= delivery.pickup_deadline => true,
            DeliveryStatus::PickedUp | DeliveryStatus::InTransit
                if now >= delivery.refund_after =>
            {
                true
            }
            _ => return Err(Error::NotRefundable),
        };

        if has_escrow {
            let token_client = token::Client::new(&env, &delivery.token);
            token_client.transfer(&env.current_contract_address(), &business, &delivery.amount);
        }

        delivery.status = DeliveryStatus::Refunded;
        delivery.refunded_at = Some(now);
        storage::set_delivery(&env, &delivery);
        events::payment_refunded(
            &env,
            delivery_id,
            &business,
            if has_escrow { delivery.amount } else { 0 },
        );
        Ok(())
    }

    pub fn get_delivery(env: Env, delivery_id: u64) -> Result<Delivery, Error> {
        storage::require_initialized(&env)?;
        storage::get_delivery(&env, delivery_id)
    }

    pub fn get_token(env: Env) -> Result<Address, Error> {
        storage::token(&env)
    }

    pub fn get_version(env: Env) -> Result<u32, Error> {
        storage::version(&env)
    }
}

#[cfg(test)]
mod test;
