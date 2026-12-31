//! Logging in with the phone: the user scans a code. Linking happens inside a connection, so
//! whoever holds it (`super::run`, `session`) gets the orders, one by one.

use crate::application::login::LoginOrder;
use crate::application::ports::Login;
use tokio::sync::mpsc::UnboundedSender;

pub struct PhoneLogin(pub UnboundedSender<LoginOrder>);

impl PhoneLogin {
    fn order(&self, order: LoginOrder) {
        // Nobody listens once the connection could not even start, and the state says why.
        let _ = self.0.send(order);
    }
}

impl Login for PhoneLogin {
    fn start(&self) {
        self.order(LoginOrder::Start);
    }

    fn cancel(&self) {
        self.order(LoginOrder::Cancel);
    }

    fn log_out(&self) {
        self.order(LoginOrder::LogOut);
    }
}
