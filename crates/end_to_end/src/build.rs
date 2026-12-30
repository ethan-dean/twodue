use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use workbench::environment::SERVICES;

const CONFIGURATION: [&str; 4] = [
    "router/router.yaml",
    "router/supergraph.graphql",
    "router/operations.json",
    "router/hive_router.sha256",
];

pub fn identifier(root: &Path) -> String {
    let executable = std::env::current_exe().expect("the executable has a path");
    let binaries = executable.parent().expect("executables have a directory");
    let binaries = SERVICES.iter().map(|name| binaries.join(name));
    let files = binaries.chain(CONFIGURATION.iter().map(|path| root.join(path)));
    let mut digest = Sha256::new();
    for file in files {
        let bytes = std::fs::read(&file);
        let bytes = bytes.unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        digest.update(
            u64::try_from(bytes.len())
                .expect("lengths fit")
                .to_be_bytes(),
        );
        digest.update(&bytes);
    }
    let digest = digest.finalize();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn record_path_pure(root: &Path, build: &str) -> PathBuf {
    root.join(".local/end_to_end_passes")
        .join(format!("{build}.json"))
}

pub fn record_pass(root: &Path, build: &str, passes: u32) {
    let path = record_path_pure(root, build);
    std::fs::create_dir_all(path.parent().expect("it is in a directory")).expect("it is made");
    let record = serde_json::json!({
        "build": build,
        "passes": passes,
        "finishedAt": crate::api::now().to_rfc3339(),
    });
    std::fs::write(path, record.to_string()).expect("the record is written");
}

pub fn has_passed(root: &Path, build: &str) -> bool {
    record_path_pure(root, build).is_file()
}
