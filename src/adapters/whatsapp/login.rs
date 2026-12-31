//! Logging in with the phone: the user scans a code. Linking happens inside a connection, so
//! whoever holds it (`super::run`, `session`) gets the orders, one by one.

use crate::application::ports::Login;
use tokio::sync::mpsc::UnboundedSender;

/// What the user does about their account.
#[derive(Debug, PartialEq)]
pub enum Order {
    /// The first time, or again after the codes ran out.
    Start,
    Cancel,
    LogOut,
}

pub struct PhoneLogin(pub UnboundedSender<Order>);

impl PhoneLogin {
    fn order(&self, order: Order) {
        // Nobody listens once the connection could not even start, and the state says why.
        let _ = self.0.send(order);
    }
}

impl Login for PhoneLogin {
    fn start(&self) {
        self.order(Order::Start);
    }

    fn cancel(&self) {
        self.order(Order::Cancel);
    }

    fn log_out(&self) {
        self.order(Order::LogOut);
    }
}
