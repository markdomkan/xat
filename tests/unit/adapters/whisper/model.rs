use super::*;
use std::net::TcpListener;
use std::sync::Mutex;

/// A model that a server of this computer gives once.
fn model(sha256: &'static str) -> Model {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", server.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut client, _) = server.accept().unwrap();
        let _ = client.read(&mut [0; 1024]);
        let _ = client.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");
    });
    Model {
        name: "model.bin",
        url: url.leak(),
        bytes: 5,
        sha256,
    }
}

#[test]
fn a_model_is_kept_once_it_is_complete() {
    let folder = tempfile::tempdir().unwrap();
    let model = model("2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824");
    let shown = Mutex::new(vec![]);
    let progress = |percent| shown.lock().unwrap().push(percent);
    model.download(folder.path(), progress).unwrap();
    assert!(model.is_in(folder.path()));
    assert_eq!(shown.lock().unwrap().last(), Some(&100));
}

#[test]
fn a_damaged_model_is_not_kept() {
    let folder = tempfile::tempdir().unwrap();
    let model = model("another");
    assert!(model.download(folder.path(), |_| {}).is_err());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
}
