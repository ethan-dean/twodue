use rand::rand_core::UnwrapErr;
use rsa::pkcs8::{EncodePrivateKey, LineEnding};
use std::collections::BTreeMap;
use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::router_binary;

pub const SERVICES: [&str; 4] = ["identity", "todos", "lists", "routines"];
pub const PORT_BASE_LOCAL: u16 = 4100;
pub const PORT_COUNT: u16 = 20;
const PORT_NATS: u16 = 11;
const PORT_POSTGRES: u16 = 10;
const PORT_MAILBOX: u16 = 12;
const PORT_NATS_MONITOR: u16 = 13;
const PORT_ROUTER_OPEN: u16 = 14;
const ENFORCED: &str = "require_id: true";
const KEY_BITS: usize = 2048;
const READY_ATTEMPTS_MAX: u32 = 600;
const READY_DELAY: Duration = Duration::from_millis(100);
const STOP_ATTEMPTS_MAX: u32 = 150;

pub struct Environment {
    pub root: PathBuf,
    pub directory: PathBuf,
    pub port_base: u16,
    pub log_statements: bool,
    pub variables: BTreeMap<String, String>,
    binaries: PathBuf,
}

pub fn parse_variables_pure(
    source: &str,
    port_base: u16,
    directory: &str,
) -> Vec<(String, String)> {
    source
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| {
            let value = move_ports_pure(value.trim_matches('"'), port_base);
            (
                name.to_owned(),
                value.replace(".local/", &format!("{directory}/")),
            )
        })
        .collect()
}

fn move_ports_pure(value: &str, port_base: u16) -> String {
    (0..PORT_COUNT)
        .rev()
        .fold(value.to_owned(), |moved, offset| {
            let from = (PORT_BASE_LOCAL + offset).to_string();
            if moved == from {
                return (port_base + offset).to_string();
            }
            moved.replace(
                &format!("127.0.0.1:{from}"),
                &format!("127.0.0.1:{}", port_base + offset),
            )
        })
}

impl Environment {
    pub fn new(root: &Path, directory: &Path, port_base: u16) -> Self {
        assert!(port_base > 1024);
        let source = std::fs::read_to_string(root.join(".env.example")).expect("settings exist");
        let directory_text = directory.to_str().expect("paths are UTF-8");
        let variables = parse_variables_pure(&source, port_base, directory_text);
        let executable = std::env::current_exe().expect("the executable has a path");
        Self {
            root: root.to_owned(),
            directory: directory.to_owned(),
            port_base,
            log_statements: false,
            variables: variables.into_iter().collect(),
            binaries: executable
                .parent()
                .expect("executables have a directory")
                .to_owned(),
        }
    }

    pub fn url_pure(&self, offset: u16) -> String {
        assert!(offset < PORT_COUNT);
        format!("http://127.0.0.1:{}", self.port_base + offset)
    }

    pub fn mailbox_url_pure(&self) -> String {
        self.url_pure(PORT_MAILBOX)
    }

    pub fn open_router_port_pure(&self) -> u16 {
        self.port_base + PORT_ROUTER_OPEN
    }

    pub fn open_router_url_pure(&self) -> String {
        self.url_pure(PORT_ROUTER_OPEN)
    }

    pub fn database_url_pure(&self, name: &str) -> String {
        self.variables[&format!("{}_DATABASE_URL", name.to_uppercase())].clone()
    }

    pub async fn start(&self) -> Result<(), String> {
        std::fs::create_dir_all(self.directory.join("logs")).map_err(|error| error.to_string())?;
        std::fs::create_dir_all(self.directory.join("pids")).map_err(|error| error.to_string())?;
        let router = router_binary::ensure(&self.root).await?;
        self.write_signing_key()?;
        self.create_database()?;
        self.start_postgres().await?;
        self.start_nats().await?;
        self.start_mailbox().await?;
        for name in SERVICES {
            self.start_service(name)?;
        }
        for name in SERVICES {
            self.wait_for_service(name).await?;
        }
        self.start_routers(&router).await
    }

    async fn start_routers(&self, router: &Path) -> Result<(), String> {
        let mut command = Command::new(router);
        command.envs(&self.variables);
        self.spawn("router", command)?;
        let mut command = Command::new(router);
        command.envs(&self.variables);
        command.env("PORT", self.open_router_port_pure().to_string());
        command.env("ROUTER_CONFIG_FILE_PATH", self.write_open_configuration()?);
        self.spawn("router_open", command)?;
        self.wait_for("router", &format!("{}/health", self.url_pure(0)))
            .await?;
        let url = format!("{}/health", self.open_router_url_pure());
        self.wait_for("router_open", &url).await
    }

    fn write_open_configuration(&self) -> Result<PathBuf, String> {
        let directory = self.root.join("router");
        let source = std::fs::read_to_string(directory.join("router.yaml"))
            .map_err(|error| error.to_string())?;
        assert!(source.matches(ENFORCED).count() == 1);
        let open = source
            .replace(ENFORCED, "require_id: false")
            .replace("path: ./", &format!("path: {}/", directory.display()));
        let path = self.directory.join("router_open.yaml");
        std::fs::write(&path, open).map_err(|error| error.to_string())?;
        std::path::absolute(path).map_err(|error| error.to_string())
    }

    fn write_signing_key(&self) -> Result<(), String> {
        let path = PathBuf::from(&self.variables["IDENTITY_SIGNING_KEY_FILE"]);
        if path.exists() {
            return Ok(());
        }
        let mut random = UnwrapErr(rand::rngs::SysRng);
        let key = rsa::PrivateKey::new(&mut random, KEY_BITS).map_err(|e| e.to_string())?;
        let text = key
            .to_pkcs8_pem(LineEnding::LF)
            .map_err(|error| error.to_string())?;
        std::fs::write(path, text.as_bytes()).map_err(|error| error.to_string())
    }

    fn create_database(&self) -> Result<(), String> {
        let data = self.directory.join("postgres");
        if data.exists() {
            return Ok(());
        }
        let mut command = Command::new("initdb");
        command.args([
            "--auth=trust",
            "--username=twodue",
            "--encoding=UTF8",
            "--locale=C",
        ]);
        run_quietly(command.arg("-D").arg(&data))
    }

    pub async fn start_postgres(&self) -> Result<(), String> {
        let port = self.port_base + PORT_POSTGRES;
        let mut command = Command::new("postgres");
        command
            .arg("-D")
            .arg(self.directory.join("postgres"))
            .args(["-p", &port.to_string()]);
        command.args(["-h", "127.0.0.1", "-k", "", "-c", "shared_buffers=32MB"]);
        command.args(["-c", "max_connections=60", "-c", "max_wal_size=256MB"]);
        if self.log_statements {
            command.args(["-c", "log_statement=all", "-c", "log_line_prefix="]);
            command.args(["-c", "log_parameter_max_length=0"]);
        }
        command.env("LC_ALL", "C");
        self.spawn("postgres", command)?;
        for _ in 0..READY_ATTEMPTS_MAX {
            if self.psql("postgres", "SELECT 1").is_ok() {
                return self.create_service_databases();
            }
            tokio::time::sleep(READY_DELAY).await;
        }
        Err("postgres did not start".to_owned())
    }

    fn create_service_databases(&self) -> Result<(), String> {
        for name in SERVICES {
            let query = format!("SELECT count(*) FROM pg_database WHERE datname = '{name}'");
            if self.psql("postgres", &query)?.trim() == "0" {
                self.psql("postgres", &format!("CREATE DATABASE {name}"))?;
            }
        }
        Ok(())
    }

    pub fn psql(&self, database: &str, query: &str) -> Result<String, String> {
        let port = (self.port_base + PORT_POSTGRES).to_string();
        let output = Command::new("psql")
            .args([
                "-h",
                "127.0.0.1",
                "-p",
                &port,
                "-U",
                "twodue",
                "-d",
                database,
            ])
            .args(["-v", "ON_ERROR_STOP=1", "-X", "-q", "-A", "-t", "-c", query])
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            return String::from_utf8(output.stdout).map_err(|error| error.to_string());
        }
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }

    pub async fn start_nats(&self) -> Result<(), String> {
        let port = (self.port_base + PORT_NATS).to_string();
        let monitor = (self.port_base + PORT_NATS_MONITOR).to_string();
        let mut command = Command::new("nats-server");
        command.args(["-a", "127.0.0.1", "-p", &port, "-m", &monitor, "-js", "-sd"]);
        command.arg(self.directory.join("nats"));
        self.spawn("nats", command)?;
        self.wait_for(
            "nats",
            &format!("{}/healthz", self.url_pure(PORT_NATS_MONITOR)),
        )
        .await
    }

    pub async fn start_mailbox(&self) -> Result<(), String> {
        let mut command = Command::new(self.binaries.join("workbench"));
        command.args([
            "mailbox",
            &format!("127.0.0.1:{}", self.port_base + PORT_MAILBOX),
        ]);
        self.spawn("mailbox", command)?;
        self.wait_for("mailbox", &format!("{}/health", self.mailbox_url_pure()))
            .await
    }

    pub fn start_service(&self, name: &str) -> Result<(), String> {
        assert!(SERVICES.contains(&name));
        self.start_copy(name, name, &[])
    }

    pub fn start_copy(
        &self,
        process: &str,
        service: &str,
        settings: &[(&str, String)],
    ) -> Result<(), String> {
        assert!(SERVICES.contains(&service));
        let mut command = Command::new(self.binaries.join(service));
        command.envs(&self.variables);
        for (name, value) in settings {
            assert!(self.variables.contains_key(*name));
            command.env(name, value);
        }
        self.spawn(process, command)
    }

    pub async fn wait_for_service(&self, name: &str) -> Result<(), String> {
        let index = SERVICES
            .iter()
            .position(|service| *service == name)
            .ok_or("no such service")?;
        let offset = u16::try_from(index).expect("services are few") + 1;
        self.wait_for(name, &format!("{}/health/ready", self.url_pure(offset)))
            .await
    }

    async fn wait_for(&self, name: &str, url: &str) -> Result<(), String> {
        for _ in 0..READY_ATTEMPTS_MAX {
            if reqwest::get(url)
                .await
                .is_ok_and(|response| response.status().is_success())
            {
                return Ok(());
            }
            if !self.is_running(name) {
                return Err(format!(
                    "{name} stopped, see {}",
                    self.log_path_pure(name).display()
                ));
            }
            tokio::time::sleep(READY_DELAY).await;
        }
        Err(format!("{name} did not become ready"))
    }

    pub fn log_path_pure(&self, name: &str) -> PathBuf {
        self.directory.join("logs").join(format!("{name}.log"))
    }

    fn pid_path_pure(&self, name: &str) -> PathBuf {
        self.directory.join("pids").join(name)
    }

    fn spawn(&self, name: &str, mut command: Command) -> Result<(), String> {
        let log = File::options()
            .create(true)
            .append(true)
            .open(self.log_path_pure(name));
        let log = log.map_err(|error| error.to_string())?;
        let errors = log.try_clone().map_err(|error| error.to_string())?;
        command.current_dir(&self.root).process_group(0);
        command.stdin(Stdio::null()).stdout(log).stderr(errors);
        let child: Child = command
            .spawn()
            .map_err(|error| format!("{name}: {error}"))?;
        let pid = child.id().to_string();
        reap(child);
        std::fs::write(self.pid_path_pure(name), pid).map_err(|error| error.to_string())
    }

    pub fn pid(&self, name: &str) -> Option<u32> {
        std::fs::read_to_string(self.pid_path_pure(name))
            .ok()?
            .parse()
            .ok()
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.pid(name).is_some_and(|pid| {
            let status = Command::new("ps")
                .args(["-o", "stat=", "-p", &pid.to_string()])
                .output();
            status.is_ok_and(|status| {
                let state = String::from_utf8_lossy(&status.stdout).trim().to_owned();
                !state.is_empty() && !state.starts_with('Z')
            })
        })
    }

    pub fn signal(&self, name: &str, signal: &str) {
        if let Some(pid) = self.pid(name).filter(|_| self.is_running(name)) {
            let _ = Command::new("kill")
                .args([signal, &pid.to_string()])
                .stderr(Stdio::null())
                .status();
        }
    }

    pub fn stop_one(&self, name: &str, signal: &str) {
        self.signal(name, signal);
        for _ in 0..STOP_ATTEMPTS_MAX {
            if !self.is_running(name) {
                break;
            }
            std::thread::sleep(READY_DELAY);
        }
        self.signal(name, "-KILL");
        let _ = std::fs::remove_file(self.pid_path_pure(name));
    }

    pub fn clear(&self) {
        self.stop();
        for name in ["postgres", "nats", "logs", "pids"] {
            let _ = std::fs::remove_dir_all(self.directory.join(name));
        }
    }

    fn started_names(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.directory.join("pids")) else {
            return Vec::new();
        };
        let names = entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }

    pub fn stop(&self) {
        let infrastructure = ["mailbox", "nats", "postgres"];
        let mut servers = self.started_names();
        servers.retain(|name| !infrastructure.contains(&name.as_str()));
        for name in &servers {
            self.signal(name, "-TERM");
        }
        for name in &servers {
            self.stop_one(name, "-TERM");
        }
        self.stop_one("mailbox", "-TERM");
        self.stop_one("nats", "-TERM");
        self.stop_one("postgres", "-INT");
    }
}

fn reap(mut child: Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

fn run_quietly(command: &mut Command) -> Result<(), String> {
    let output = command.output().map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).into_owned())
}

pub fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(2)
        .expect("the crate is two levels deep")
        .to_owned()
}
