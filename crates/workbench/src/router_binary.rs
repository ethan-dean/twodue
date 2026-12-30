use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const VERSION: &str = "0.6.2";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

pub fn file_hash_pure(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn expected_hash_pure(listing: &str, asset: &str) -> Option<String> {
    listing.lines().find_map(|line| {
        let (hash, name) = line.split_once("  ")?;
        (name == asset).then(|| hash.to_owned())
    })
}

const fn architecture_pure() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "amd64"
    }
}

const fn system_pure() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

pub async fn ensure(root: &Path) -> Result<PathBuf, String> {
    let asset = format!("hive_router_{}_{}", system_pure(), architecture_pure());
    let listing = std::fs::read_to_string(root.join("router/hive_router.sha256"))
        .map_err(|error| error.to_string())?;
    let expected = expected_hash_pure(&listing, &asset).ok_or("no checksum for this machine")?;
    let directory = root.join(".local/bin");
    let path = directory.join(format!("hive_router-{VERSION}"));
    if std::fs::read(&path).is_ok_and(|bytes| file_hash_pure(&bytes) == expected) {
        return Ok(path);
    }
    let url = format!(
        "https://github.com/graphql-hive/router/releases/download/hive-router%2Fv{VERSION}/{asset}"
    );
    let client = reqwest::Client::builder().timeout(DOWNLOAD_TIMEOUT).build();
    let response = client
        .map_err(|error| error.to_string())?
        .get(url)
        .send()
        .await;
    let bytes = response
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| error.to_string())?
        .bytes()
        .await
        .map_err(|error| error.to_string())?;
    if file_hash_pure(&bytes) != expected {
        return Err("the router download does not match its checksum".to_owned());
    }
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    std::fs::write(&path, &bytes).map_err(|error| error.to_string())?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .map_err(|error| error.to_string())?;
    Ok(path)
}
