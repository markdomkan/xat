/// How the user gets into their account of a channel, and out of it. Each order only starts it: what
/// the channel needs from the user, and how it ends, comes as a `ConnectionEvent`.
pub trait Login: Send + Sync {
    /// Ask the user for what it takes to let them in.
    fn start(&self);

    /// The user is not in yet and does not want to any more: forget what there is of the account.
    fn cancel(&self);

    /// End the session and delete it from this computer, even when the service can't be told
    /// (offline).
    fn log_out(&self);
}
