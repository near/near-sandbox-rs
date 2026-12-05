use fs4::fs_std::FileExt;
use near_account_id::AccountId;
use std::net::SocketAddrV4;
use std::process::Stdio;
use std::time::Duration;
use std::{fs::File, net::Ipv4Addr};
use tempfile::TempDir;
use tokio::net::TcpSocket;
use tokio::process::Child;
use tracing::{error, info, warn};

use crate::config::{self, SandboxConfig};
use crate::error_kind::{SandboxError, SandboxRpcError, TcpError};
use crate::runner::{incompatibility_hint, init_with_version, run_neard_with_port_guards};
use crate::sandbox::account::{AccountCreation, AccountImport};
use crate::sandbox::patch::PatchState;

#[cfg(feature = "singleton_cleanup")]
use crate::runner::cleanup::CleanupGuard;

pub mod account;
pub mod patch;

/// Request an unused port, bound by TcpListener from the OS.
async fn pick_unused_port_guard() -> Result<TcpSocket, SandboxError> {
    // Port 0 means the OS gives us an unused port
    // Important to use localhost as using 0.0.0.0 leads to users getting brief firewall popups to
    // allow inbound connections on MacOS.
    let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0);
    let tcp_socket = TcpSocket::new_v4().map_err(|_| TcpError::SocketCreationError)?;

    // Use SO_REUSEADDR to allow neard to bind the port immediatelly after we release it here
    // without waiting for TIME_WAIT timeout.
    // More details: https://stackoverflow.com/questions/14388706/how-do-so-reuseaddr-and-so-reuseport-differ/14388707#14388707
    tcp_socket
        .set_reuseaddr(true)
        .map_err(|_| TcpError::SocketSetReuseAddrError)?;

    tcp_socket
        .bind(std::net::SocketAddr::V4(addr))
        .map_err(|e| TcpError::BindError(addr.port(), e))?;

    Ok(tcp_socket)
}

/// Acquire an unused port that is bound with TcpListener, and lock it for the duration until the sandbox server has
/// been started.
async fn acquire_unused_port_guard() -> Result<(TcpSocket, File), SandboxError> {
    loop {
        let port_guard = pick_unused_port_guard().await?;
        let lockpath = std::env::temp_dir().join(format!(
            "near-sandbox-port{}.lock",
            port_guard
                .local_addr()
                .map_err(TcpError::LocalAddrError)?
                .port()
        ));
        let lockfile = File::create(lockpath).map_err(TcpError::LockingError)?;
        if lockfile.try_lock_exclusive().unwrap_or(false) {
            break Ok((port_guard, lockfile));
        }
    }
}

/// Try to acquire a specific port and lock it.
/// Returns the port and lock file if successful.
async fn try_acquire_specific_port_guard(port: u16) -> Result<(TcpSocket, File), SandboxError> {
    let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    let tcp_socket = TcpSocket::new_v4().map_err(|_| TcpError::SocketCreationError)?;

    // Use SO_REUSEADDR to allow neard to bind the port immediatelly after we release it here
    // without waiting for TIME_WAIT timeout.
    // More details: https://stackoverflow.com/questions/14388706/how-do-so-reuseaddr-and-so-reuseport-differ/14388707#14388707
    tcp_socket
        .set_reuseaddr(true)
        .map_err(|_| TcpError::SocketSetReuseAddrError)?;

    tcp_socket
        .bind(std::net::SocketAddr::V4(addr))
        .map_err(|e| TcpError::BindError(addr.port(), e))?;

    let port = tcp_socket
        .local_addr()
        .map_err(TcpError::LocalAddrError)?
        .port();

    let lockpath = std::env::temp_dir().join(format!("near-sandbox-port{port}.lock"));
    let lockfile = File::create(&lockpath).map_err(TcpError::LockingError)?;
    let locked = lockfile
        .try_lock_exclusive()
        .map_err(TcpError::LockingError)?;
    if !locked {
        return Err(TcpError::LockingError(std::io::Error::new(
            std::io::ErrorKind::WouldBlock,
            format!("port {port} is already locked by another process"),
        ))
        .into());
    }

    Ok((tcp_socket, lockfile))
}

async fn acquire_or_lock_port(
    configured_port: Option<u16>,
) -> Result<(TcpSocket, File), SandboxError> {
    match configured_port {
        Some(port) => try_acquire_specific_port_guard(port).await,
        None => acquire_unused_port_guard().await,
    }
}

/// An sandbox instance that can be used to launch local near network to test against.
///
/// All the [examples](https://github.com/near/near-api-rs/tree/main/examples) are using Sandbox implementation.
///
/// This is work-in-progress and not all the features are supported yet.
pub struct Sandbox {
    /// Home directory for sandbox instance. Will be cleaned up once Sandbox is dropped
    pub home_dir: TempDir,
    /// URL that can be used to access RPC. In format of `http://127.0.0.1:{port}`
    pub rpc_addr: String,
    /// File lock preventing other processes from using the same RPC port until this sandbox is started
    pub rpc_port_lock: File,
    /// File lock preventing other processes from using the same network port until this sandbox is started
    pub net_port_lock: File,
    /// Sandboxed neard process
    process: Child,
    /// Internal sandbox cleanup guard for statically stored [`Sandbox`]
    #[cfg(feature = "singleton_cleanup")]
    _sandbox_guard: CleanupGuard,
}

impl Sandbox {
    /// Start a new sandbox with the default near-sandbox-utils version.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use near_sandbox::*;
    ///
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// // Launch with default config and version
    /// let sandbox = Sandbox::start_sandbox().await?;
    /// println!("Sandbox RPC endpoint: {}", sandbox.rpc_addr);
    /// // ... do your testing ...
    /// # Ok(())
    /// # }
    /// ```
    pub async fn start_sandbox() -> Result<Self, SandboxError> {
        Self::start_sandbox_with_config_and_version(
            SandboxConfig::default(),
            crate::DEFAULT_NEAR_SANDBOX_VERSION,
        )
        .await
    }

    /// Start a new sandbox with the given near-sandbox-utils version.
    ///
    /// # Arguments
    /// * `version` - the version of the near-sandbox-utils to use.
    ///
    /// # Exmaple:
    ///
    /// ```rust,no_run
    /// use near_sandbox::*;
    ///
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// // Launch with default config
    /// let sandbox = Sandbox::start_sandbox_with_version("2.6.3").await?;
    /// println!("Sandbox RPC endpoint: {}", sandbox.rpc_addr);
    /// // ... do your testing ...
    /// # Ok(())
    /// # }
    /// ```
    pub async fn start_sandbox_with_version(version: &str) -> Result<Self, SandboxError> {
        Self::start_sandbox_with_config_and_version(SandboxConfig::default(), version).await
    }

    /// Start a new sandbox with the custom configuration and default version.
    ///
    /// # Arguments
    /// * `config` - custom configuration for the sandbox
    ///
    /// # Example
    ///
    /// ``` rust,no_run
    /// use near_sandbox::*;
    /// use near_token::NearToken;
    /// use serde_json::json;
    ///
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let mut cfg = SandboxConfig::default();
    /// cfg.rpc_port = Some(3030);
    /// cfg.additional_genesis = Some(json!({ "epoch_length": 200 }));
    /// cfg.additional_accounts = vec![
    ///     GenesisAccount {
    ///         account_id: "bob.near".parse().unwrap(),
    ///         public_key: "ed25519:...".to_string(),
    ///         private_key: "ed25519:...".to_string(),
    ///         balance: NearToken::from_near(10_000),
    ///     },
    /// ];
    ///
    /// let sandbox = Sandbox::start_sandbox_with_config(cfg).await?;
    /// println!("Custom sandbox running at {}", sandbox.rpc_addr);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn start_sandbox_with_config(config: SandboxConfig) -> Result<Self, SandboxError> {
        Self::start_sandbox_with_config_and_version(config, crate::DEFAULT_NEAR_SANDBOX_VERSION)
            .await
    }

    /// Start a new sandbox with a custom configuration and specific near-sandbox-utils version.
    ///
    /// # Arguments
    /// * `config` - custom configuration for the sandbox
    /// * `version` - the version of the near-sandbox-utils to use
    ///
    /// # Example
    ///
    /// ``` rust,no_run
    /// use near_sandbox::*;
    /// use near_token::NearToken;
    /// use serde_json::json;
    ///
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let mut cfg = SandboxConfig::default();
    /// cfg.rpc_port = Some(3030);
    /// cfg.additional_genesis = Some(json!({ "epoch_length": 200 }));
    /// cfg.additional_accounts = vec![
    ///     GenesisAccount {
    ///         account_id: "bob.near".parse().unwrap(),
    ///         public_key: "ed25519:...".to_string(),
    ///         private_key: "ed25519:...".to_string(),
    ///         balance: NearToken::from_near(10_000),
    ///     },
    /// ];
    ///
    /// let sandbox = Sandbox::start_sandbox_with_config_and_version(cfg, "2.6.3").await?;
    /// println!("Custom sandbox running at {}", sandbox.rpc_addr);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn start_sandbox_with_config_and_version(
        config: SandboxConfig,
        version: &str,
    ) -> Result<Self, SandboxError> {
        suppress_sandbox_logs_if_required();
        let home_dir = Self::init_home_dir_with_version(version).await?;

        config::set_sandbox_configs_with_config(&home_dir, &config)?;
        config::set_sandbox_genesis_with_config(&home_dir, &config)?;

        let max_num_port_retries = config
            .port_transfer_retries
            .or_else(|| {
                std::env::var("NEAR_SANDBOX_PORT_TRANSFER_RETRY")
                    .ok()
                    .and_then(|s| s.parse::<usize>().ok())
            })
            .unwrap_or(5usize);

        let max_num_port_retries = max_num_port_retries.max(1);

        for attempt in 1..=max_num_port_retries {
            let (rpc_guard, rpc_port_lock) = acquire_or_lock_port(config.rpc_port).await?;
            let (net_guard, net_port_lock) = acquire_or_lock_port(config.net_port).await?;

            let rpc_addr = crate::runner::rpc_socket(
                rpc_guard
                    .local_addr()
                    .map_err(TcpError::LocalAddrError)?
                    .port(),
            );

            // NOTE: We the silence output to `stderr` of the `neard` up until last retry, so we
            // don't confuse user in case there is port collision during retries.
            let stderr_for_child = if attempt < max_num_port_retries {
                Some(Stdio::null())
            } else {
                None
            };

            let mut child = run_neard_with_port_guards(
                home_dir.path(),
                version,
                rpc_guard,
                net_guard,
                stderr_for_child,
            )?;

            info!(target: "sandbox", "Attempting to start a sandbox at {} with pid={:?}", rpc_addr, child.id());

            let rpc_addr = format!("http://{rpc_addr}");

            match Self::wait_until_ready(&rpc_addr, &mut child).await {
                Ok(()) => {
                    info!(target: "sandbox", "Started up sandbox at {} with pid={:?}", rpc_addr, child.id());

                    let sandbox: Self;
                    #[cfg(feature = "singleton_cleanup")]
                    {
                        let sandbox_guard =
                            CleanupGuard::new(child.id().expect("sandbox process must have PID"));

                        sandbox = Self {
                            home_dir,
                            rpc_addr,
                            rpc_port_lock,
                            net_port_lock,
                            process: child,
                            _sandbox_guard: sandbox_guard,
                        };
                    }
                    #[cfg(not(feature = "singleton_cleanup"))]
                    {
                        sandbox = Self {
                            home_dir,
                            rpc_addr,
                            rpc_port_lock,
                            net_port_lock,
                            process: child,
                        };
                    }

                    return Ok(sandbox);
                }
                Err(SandboxError::TimeoutError) if attempt < max_num_port_retries => {
                    warn!(
                        target: "sandbox",
                        "Sandbox startup attempt {}/{} timed out, retrying...",
                        attempt,
                        max_num_port_retries
                    );

                    child.kill().await.map_err(SandboxError::ShutdownError)?;
                    child.wait().await.map_err(SandboxError::ShutdownError)?;

                    let data_dir = home_dir.path().join("data");
                    if data_dir.exists() {
                        std::fs::remove_dir_all(data_dir).map_err(SandboxError::FileError)?;
                    }

                    continue;
                }
                Err(SandboxError::TimeoutError) => {
                    error!(target: "sandbox", "Couldn't start sandbox after {} attempts", max_num_port_retries);

                    child.kill().await.map_err(SandboxError::ShutdownError)?;
                    child.wait().await.map_err(SandboxError::ShutdownError)?;

                    return Err(SandboxError::SandboxStartupRetriesExhausted(
                        max_num_port_retries,
                    ));
                }
                Err(SandboxError::SandboxExited(_)) if attempt < max_num_port_retries => {
                    warn!(
                        target: "sandbox",
                        "Sandbox process exited during startup attempt {}/{}, retrying...",
                        attempt,
                        max_num_port_retries
                    );

                    drop(child);

                    let data_dir = home_dir.path().join("data");
                    if data_dir.exists() {
                        std::fs::remove_dir_all(data_dir).map_err(SandboxError::FileError)?;
                    }

                    continue;
                }
                Err(e @ SandboxError::SandboxExited(_)) => return Err(e),
                Err(e) => {
                    child.kill().await.expect("couldn't kill child");
                    return Err(e);
                }
            }
        }

        unreachable!(
            "We return Sandbox instance or error via previous loop. loop is ensured to have at least one run"
        );
    }

    async fn init_home_dir_with_version(version: &str) -> Result<TempDir, SandboxError> {
        let home_dir = tempfile::tempdir().map_err(SandboxError::FileError)?;

        let output = init_with_version(&home_dir, version)?
            .wait_with_output()
            .await
            .map_err(SandboxError::RuntimeError)?;
        info!(target: "sandbox", "sandbox init: {:?}", output);

        if !output.status.success() {
            let stderr_output = String::from_utf8_lossy(&output.stderr);
            let stderr_lines = stderr_output
                .trim()
                .lines()
                .rev()
                .take(20)
                .collect::<Vec<_>>();
            let stderr = stderr_lines
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            let hint = incompatibility_hint(output.status.code(), &stderr).unwrap_or_default();
            return Err(SandboxError::SandboxInitError(format!(
                "{}; stderr: {}{}",
                output.status, stderr, hint
            )));
        }

        Ok(home_dir)
    }

    async fn wait_until_ready(rpc: &str, child: &mut Child) -> Result<(), SandboxError> {
        let timeout_secs = std::env::var("NEAR_RPC_TIMEOUT_SECS").map_or(10, |secs| {
            secs.parse::<u64>()
                .expect("Failed to parse NEAR_RPC_TIMEOUT_SECS")
        });

        let mut interval = tokio::time::interval(Duration::from_millis(500));
        let status_url = format!("{rpc}/status");
        for _ in 0..timeout_secs * 2 {
            interval.tick().await;
            if let Some(status) = child.try_wait().map_err(SandboxError::RuntimeError)? {
                let hint = incompatibility_hint(status.code(), "").unwrap_or_default();
                return Err(SandboxError::SandboxExited(format!("{status}{hint}")));
            }

            let url = status_url.clone();
            let response = tokio::task::spawn_blocking(move || ureq::get(&url).call())
                .await
                .map_err(|e| SandboxError::RuntimeError(std::io::Error::other(e)))?;
            if response.is_ok() {
                return Ok(());
            }
        }
        Err(SandboxError::TimeoutError)
    }

    async fn get_block_height(&self) -> Result<u64, SandboxRpcError> {
        let response = self
            .send_request(
                &self.rpc_addr,
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": "0",
                    "method": "status",
                }),
            )
            .await?;

        response
            .get("result")
            .and_then(|r| r.get("sync_info"))
            .and_then(|s| s.get("latest_block_height"))
            .and_then(|h| h.as_u64())
            .ok_or(SandboxRpcError::UnexpectedResponse)
    }

    pub async fn fast_forward(&self, blocks: u64) -> Result<(), SandboxRpcError> {
        let initial_height = self.get_block_height().await?;
        let target_height = initial_height + blocks;

        self.send_request(
            &self.rpc_addr,
            serde_json::json!({
                "jsonrpc": "2.0",
                "id": "0",
                "method": "sandbox_fast_forward",
                "params": {
                    "delta_height": blocks,
                },
            }),
        )
        .await?;

        // Poll until blocks are produced (30 second timeout)
        let timeout = Duration::from_secs(30);
        let start = std::time::Instant::now();
        let mut interval = tokio::time::interval(Duration::from_millis(100));

        loop {
            interval.tick().await;

            if start.elapsed() > timeout {
                return Err(SandboxRpcError::SandboxRpcError(format!(
                    "fast_forward timeout: expected height {} but current height is {}",
                    target_height,
                    self.get_block_height().await.unwrap_or(0)
                )));
            }

            match self.get_block_height().await {
                Ok(height) if height >= target_height => return Ok(()),
                _ => continue,
            }
        }
    }

    pub const fn patch_state(&self, account_id: AccountId) -> PatchState<'_> {
        PatchState::new(account_id, self)
    }

    /// Helper function to simplify importing an account from an RPC endpoint
    /// into the sandbox. By default, the account will add [crate::config::DEFAULT_GENESIS_ACCOUNT_PUBLIC_KEY] as the full access public key.
    ///
    /// # Arguments
    /// * `account_id` - the account id to import
    /// * `from_rpc` - the RPC endpoint to fetch the account from
    ///
    /// # Example
    /// ```rust,no_run
    /// use near_sandbox::*;
    ///
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let sandbox = Sandbox::start_sandbox().await?;
    /// let account_id = "user.testnet".parse()?;
    /// sandbox.import_account("https://rpc.testnet.near.org", account_id).send().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn import_account(
        &self,
        from_rpc: impl AsRef<str>,
        account_id: AccountId,
    ) -> AccountImport<'_> {
        AccountImport::new(account_id, from_rpc.as_ref().to_string(), self)
    }

    /// Creates a new account in the sandbox. By default, the account will have [crate::config::DEFAULT_GENESIS_ACCOUNT_BALANCE]
    /// and will have [crate::config::DEFAULT_GENESIS_ACCOUNT_PRIVATE_KEY] as the full access private key.
    ///
    /// # Arguments
    /// * `account_id` - the account id to create
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use near_sandbox::*;
    /// use near_token::NearToken;
    ///
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let sandbox = Sandbox::start_sandbox().await?;
    /// let account_id = "user.testnet".parse()?;
    /// sandbox.create_account(account_id)
    ///     .initial_balance(NearToken::from_near(1))
    ///     .public_key("ed25519:...".to_string())
    ///     .send()
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub const fn create_account(&self, account_id: AccountId) -> AccountCreation<'_> {
        AccountCreation::new(account_id, self)
    }

    async fn send_request(
        &self,
        rpc: impl AsRef<str>,
        json_body: serde_json::Value,
    ) -> Result<serde_json::Value, SandboxRpcError> {
        let url = rpc.as_ref().to_string();
        let body_json = json_body.clone();

        let response = tokio::task::spawn_blocking(move || {
            ureq::post(&url)
                .content_type("application/json")
                .send_json(&body_json)
        })
        .await
        .map_err(|e| {
            let io_err = std::io::Error::other(e.to_string());
            ureq::Error::from(io_err)
        })??;

        let body: serde_json::Value = response.into_body().read_json()?;

        if let Some(error) = body.get("error") {
            return Err(SandboxRpcError::SandboxRpcError(error.to_string()));
        }

        Ok(body)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        info!(
            target: "sandbox",
            "Cleaning up sandbox: pid={:?}",
            self.process.id()
        );

        if let Err(e) = self.process.start_kill() {
            tracing::debug!(target: "sandbox", "Kill returned error (may already be dead): {}", e);
        }

        let _ = self.process.try_wait();
    }
}

/// Turn off neard-sandbox logs by default. Users can turn them back on with
/// NEAR_ENABLE_SANDBOX_LOG=1 and specify further parameters with the custom
/// NEAR_SANDBOX_LOG for higher levels of specificity. NEAR_SANDBOX_LOG args
/// will be forward into RUST_LOG environment variable as to not conflict
/// with similar named log targets.
fn suppress_sandbox_logs_if_required() {
    if let Ok(val) = std::env::var("NEAR_ENABLE_SANDBOX_LOG") {
        if val != "0" {
            return;
        }
    }

    // non-exhaustive list of targets to suppress, since choosing a default LogLevel
    // does nothing in this case, since nearcore seems to be overriding it somehow:

    // SAFETY: well, overall, it might be unsafe, but I think it's fine here.
    // As the worst case scenario is that the logs are not suppressed, which is not a big deal.
    unsafe {
        std::env::set_var("NEAR_SANDBOX_LOG", "near=error,stats=error,network=error");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_fast_forward() {
        let sandbox = Sandbox::start_sandbox().await.unwrap();
        let network =
            near_api::NetworkConfig::from_rpc_url("sandbox", sandbox.rpc_addr.parse().unwrap());

        let height = near_api::Chain::block_number()
            .fetch_from(&network)
            .await
            .unwrap();

        sandbox.fast_forward(1000).await.unwrap();

        let new_height = near_api::Chain::block_number()
            .fetch_from(&network)
            .await
            .unwrap();

        assert!(
            new_height >= height + 1000,
            "expected new height({}) to be at least 1000 blocks higher than the original height({})",
            new_height,
            height
        );
    }

    #[cfg(feature = "__stress_test")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn test_multiple_sandboxes() {
        const NUM_ROUNDS: usize = 5;
        const NUM_HANDLES: usize = 16;

        for round in 1..=NUM_ROUNDS {
            println!("\n==== ROUND {} ====", round);

            let handles = (1..=NUM_HANDLES)
                .map(|i| {
                    tokio::spawn(async move {
                        match Sandbox::start_sandbox().await {
                            Ok(s1) => {
                                use rand::Rng;

                                let delay_ms = rand::thread_rng().gen_range(100..=500);

                                println!("+ Sandbox {} ({}) started successfully", i, s1.rpc_addr);
                                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                                drop(s1);
                            }
                            Err(e) => {
                                panic!("- Sandbox {} failed: {:?}", i, e);
                            }
                        }
                    })
                })
                .collect::<Vec<_>>();

            let results = futures::future::join_all(handles).await;
            for (i, r) in results.into_iter().enumerate() {
                r.unwrap_or_else(|e| panic!("task {} panicked or was cancelled: {:?}", i + 1, e));
            }

            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        }
    }
}
