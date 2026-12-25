//! The file with what a speech model has learnt, kept on this computer.

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

pub struct Model {
    pub name: &'static str,
    pub url: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

impl Model {
    /// It only gets its name once it is complete and checked.
    pub fn is_in(&self, folder: &Path) -> bool {
        folder.join(self.name).exists()
    }

    pub fn download(&self, folder: &Path, progress: impl Fn(u8)) -> anyhow::Result<()> {
        std::fs::create_dir_all(folder)?;
        let part = folder.join(format!("{}.part", self.name));
        let done = self
            .fetch(&part, progress)
            .and_then(|()| Ok(std::fs::rename(&part, folder.join(self.name))?));
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        done
    }

    fn fetch(&self, part: &Path, progress: impl Fn(u8)) -> anyhow::Result<()> {
        let body = agent().get(self.url).call()?.into_body();
        let mut body = body.into_reader().take(self.bytes);
        let mut file = std::fs::File::create(part)?;
        let mut hash = Sha256::new();
        let (mut chunk, mut read, mut shown) = (vec![0; 64 * 1024], 0, None);
        loop {
            let n = body.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            file.write_all(&chunk[..n])?;
            hash.update(&chunk[..n]);
            read += n as u64;
            let percent = (read * 100 / self.bytes) as u8;
            if shown.replace(percent) != Some(percent) {
                progress(percent);
            }
        }
        file.sync_all()?;
        let hash = hex(&hash.finalize());
        anyhow::ensure!(hash == self.sha256, "the model did not arrive complete");
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// Patient with slow connections, but not with a server that does not answer.
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_hours(2)))
        .build()
        .into()
}

#[cfg(test)]
mod tests {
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
}
