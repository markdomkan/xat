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
#[path = "../../../tests/unit/adapters/whisper/model.rs"]
mod tests;
