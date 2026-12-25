use super::*;
use crate::testing::state;

#[test]
fn the_codes_of_one_connection_share_a_deadline() {
    let mut st = state();
    let qr = |code: &str, expires_at| Status::Qr {
        code: code.into(),
        expires_at,
    };
    st.show_qr("first".into(), Duration::from_secs(160), 1_000);
    assert_eq!(st.status, qr("first", 1_160));
    st.show_qr("second".into(), Duration::from_secs(20), 1_060);
    assert_eq!(st.status, qr("second", 1_160));

    // A new connection starts its own.
    st.status = Status::Disconnected("Reconnecting…".into());
    st.show_qr("again".into(), Duration::from_secs(160), 2_000);
    assert_eq!(st.status, qr("again", 2_160));
}

#[test]
fn pairing_restarts_only_after_the_codes_expire() {
    let mut st = AppState {
        status: Status::Connected,
        ..state()
    };
    assert!(!st.restart_pairing());
    assert_eq!(st.status, Status::Connected);

    st.status = Status::QrExpired;
    assert!(st.restart_pairing());
    assert_eq!(st.status, Status::Starting);
    assert!(!st.restart_pairing());
}
