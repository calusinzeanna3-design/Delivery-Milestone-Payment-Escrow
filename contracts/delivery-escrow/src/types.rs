use soroban_sdk::{contracttype, Address, BytesN};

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
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Milestone {
    PickedUp,
    InTransit,
    Delivered,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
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
