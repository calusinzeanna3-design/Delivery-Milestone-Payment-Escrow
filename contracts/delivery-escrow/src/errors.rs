use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    NotInitialized = 1,
    DeliveryNotFound = 2,
    InvalidAmount = 3,
    InvalidAddress = 4,
    InvalidDeadline = 5,
    InvalidStatus = 6,
    InvalidMilestone = 7,
    Unauthorized = 8,
    NotRefundable = 9,
    ArithmeticError = 10,
}
