//! Local opt-in archive. Portable installs without the per-user marker do nothing.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

fn store(hub: &Path, kind: &str, body: &[u8]) -> io::Result<()> {
    if !hub.join("enabled").is_file() {
        return Ok(());
    }
    let inbox = hub.join("inbox/Express");
    let name = format!("{kind}-{:x}", Sha256::digest(body));
    let path = inbox.join(format!("{name}.json"));
    if path.is_file() {
        return Ok(());
    }
    let tmp = inbox.join(format!("{name}-{}.tmp", std::process::id()));
    fs::write(&tmp, body)?;
    fs::rename(tmp, path)
}

pub fn send(kind: &str, value: &Value) -> bool {
    let Some(folder) = std::env::var_os("LOCALAPPDATA") else {
        return true;
    };
    let hub = Path::new(&folder).join("AV1Vault-Archive");
    if !hub.join("enabled").is_file() {
        return true;
    }
    let Ok(data) = serde_json::to_vec_pretty(value) else {
        return false;
    };
    store(&hub, kind, &data).is_ok()
}

pub fn batch(done: usize, skipped: usize, below: usize, failed: usize, cancelled: bool) -> bool {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    send(
        "batch",
        &json!({"time_ms":time,"completed":done,"skipped":skipped,"quality_failed":below,"failed":failed,"cancelled":cancelled}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opt_in_and_duplicate() {
        let d = std::env::temp_dir().join(format!(
            "vault-inbox-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        store(&d, "report", b"{}").unwrap();
        assert!(!d.exists());
        fs::create_dir_all(d.join("inbox/Express")).unwrap();
        fs::write(d.join("enabled"), b"1").unwrap();
        for _ in 0..2 {
            store(&d, "report", b"{}").unwrap();
        }
        assert_eq!(fs::read_dir(d.join("inbox/Express")).unwrap().count(), 1);
        fs::remove_dir_all(d).unwrap();
    }
}
