use fs4::fs_std::FileExt;
use tokio::process::{Child, Command};

use std::error::Error;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::error_kind::{SandboxError, TcpError};

#[cfg(feature = "singleton_cleanup")]
pub(crate) mod cleanup;

// Must be an IP address as `neard` expects socket address for network address.
const DEFAULT_RPC_HOST: &str = "127.0.0.1";

pub fn rpc_socket(port: u16) -> String {
    format!("{DEFAULT_RPC_HOST}:{port}")
}

fn parse_glibc_version(version: &str) -> Option<(u32, u32)> {
    let (major, minor) = version.split_once('.')?;
    if major.is_empty() || !major.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    let minor_end = minor
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(minor.len());
    let minor = &minor[..minor_end];
    if minor.is_empty() {
        return None;
    }

    Some((major.parse().ok()?, minor.parse().ok()?))
}

pub(crate) fn incompatibility_hint(stderr: &str) -> Option<String> {
    let (major, minor) = stderr
        .split("GLIBC_")
        .filter_map(parse_glibc_version)
        .max()?;
    let example = if (major, minor) <= (2, 31) {
        " (e.g. Ubuntu 20.04+)"
    } else if (major, minor) <= (2, 35) {
        " (e.g. Ubuntu 22.04+)"
    } else if (major, minor) <= (2, 39) {
        " (e.g. Ubuntu 24.04+)"
    } else {
        ""
    };

    Some(format!(
        ". The sandbox binary needs glibc {major}.{minor} or newer{example}. Upgrade the system, or set NEAR_SANDBOX_BIN_PATH to a compatible neard binary or SANDBOX_ARTIFACT_URL to another download."
    ))
}

pub(crate) fn spawn_error(bin_path: &Path, err: std::io::Error) -> SandboxError {
    let missing_loader = err.kind() == std::io::ErrorKind::NotFound && bin_path.exists();
    let exec_format = err.raw_os_error() == Some(libc::ENOEXEC);
    if missing_loader || exec_format {
        SandboxError::SandboxSpawnError(format!(
            "{}: {err}. The file exists but this system cannot run it: its dynamic loader may be missing (e.g. on NixOS) or it was built for another architecture. Set NEAR_SANDBOX_BIN_PATH to a neard binary built for this system or SANDBOX_ARTIFACT_URL to another download.",
            bin_path.display()
        ))
    } else {
        SandboxError::RuntimeError(err)
    }
}

/// Initialize a sandbox node with the provided version and home directory.
pub fn init_with_version(home_dir: impl AsRef<Path>, version: &str) -> Result<Child, SandboxError> {
    let bin_path = ensure_sandbox_bin_with_version(version, install_with_version)?;
    let home_dir = home_dir.as_ref().to_str().unwrap();
    Command::new(&bin_path)
        .envs(log_vars())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args(["--home", home_dir, "init", "--fast"])
        .spawn()
        .map_err(|err| spawn_error(&bin_path, err))
}

/// Spawn neard process with port reservation guards
///
/// The TcpListeners are held until immediately before spawning to prevent
/// port reallocation by the OS. They are dropped just before Command::spawn()
/// to minimize the race window where another process could claim the ports.
///
/// `stderr` variable is passed to `neard` process and defaults to `Stdio::inherit` if `None` is passed
pub fn run_neard_with_port_guards(
    home_dir: &Path,
    version: &str,
    rpc_listener_guard: tokio::net::TcpSocket,
    net_listener_guard: tokio::net::TcpSocket,
    stderr: Option<Stdio>,
) -> Result<Child, SandboxError> {
    let bin_path = ensure_sandbox_bin_with_version(version, install_with_version)?;

    let rpc_addr = rpc_socket(
        rpc_listener_guard
            .local_addr()
            .map_err(TcpError::LocalAddrError)?
            .port(),
    );

    let net_addr = rpc_socket(
        net_listener_guard
            .local_addr()
            .map_err(TcpError::LocalAddrError)?
            .port(),
    );

    let options = &[
        "--home",
        home_dir.to_str().expect("home_dir is valid utf8"),
        "run",
        "--rpc-addr",
        &rpc_addr,
        "--network-addr",
        &net_addr,
    ];

    // NOTE: Dropping listeners in order to enable usage of ports for neard
    // not the best solution, but at least lowers the window for possible race condition
    drop(rpc_listener_guard);
    drop(net_listener_guard);

    // NOTE: We discard stderr of `neard`, as there might be port collisions resulting in `neard`
    // panicing that `near-sandbox` is taking care of.
    Command::new(&bin_path)
        .args(options)
        .envs(log_vars())
        .stderr(stderr.unwrap_or(Stdio::inherit()))
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| spawn_error(&bin_path, err))
}

const fn platform() -> Option<&'static str> {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return Some("Linux-x86_64");

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    return Some("Linux-aarch64");

    // Darwin-x86_64 is not supported for some time now.
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    return None;

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    return Some("Darwin-arm64");

    #[cfg(all(
        not(target_os = "macos"),
        not(all(target_os = "linux", target_arch = "x86_64")),
        not(all(target_os = "linux", target_arch = "aarch64"))
    ))]
    return None;
}

/// Installs sandbox node with the default version. This is a version that is usually stable
/// and has landed into mainnet to reflect the latest stable features and fixes.
pub fn install() -> Result<PathBuf, SandboxError> {
    ensure_sandbox_bin_with_version(crate::DEFAULT_NEAR_SANDBOX_VERSION, install_with_version)
}

// if the `SANDBOX_ARTIFACT_URL` env var is set, we short-circuit and use that.
fn bin_url(version: &str) -> Option<String> {
    if let Ok(val) = std::env::var("SANDBOX_ARTIFACT_URL") {
        return Some(val);
    }

    Some(format!(
        "https://s3-us-west-1.amazonaws.com/build.nearprotocol.com/nearcore/{}/{}/near-sandbox.tar.gz",
        platform()?,
        version,
    ))
}

/// Check if the sandbox version is already downloaded to the bin path.
/// It does not disambiguate between a commit hash and a tagged version, so it's recommeded to
/// pick one format and stick to it.
fn check_for_version(version: &str) -> Result<Option<PathBuf>, SandboxError> {
    let override_path = std::env::var_os("NEAR_SANDBOX_BIN_PATH").map(PathBuf::from);
    check_for_version_with_override(version, override_path.as_deref())
}

fn check_for_version_with_override(
    version: &str,
    override_path: Option<&Path>,
) -> Result<Option<PathBuf>, SandboxError> {
    // Short circuit if we are using the sandbox binary from an explicit override.
    if let Some(bin_path) = override_path {
        return Ok(Some(bin_path.to_path_buf()));
    }

    // version saved under {home}/.near/near-sandbox-{version}/near-sandbox
    let out_dir = download_path(version).join("near-sandbox");
    if !out_dir.exists() {
        return Ok(None);
    }

    Ok(Some(out_dir))
}

/// Install the sandbox node given the version, which is either a commit hash or tagged version
/// number from the nearcore project. Note that commits pushed to master within the latest 12h
/// will likely not have the binaries made available quite yet.
fn install_with_version(version: &str) -> Result<PathBuf, SandboxError> {
    if let Some(bin_path) = check_for_version(version)? {
        return Ok(bin_path);
    }

    let url = bin_url(version).ok_or_else(|| {
        SandboxError::UnsupportedPlatformError(
            "only linux-x86_64, linux-aarch64, and darwin-arm64 are supported".to_owned(),
        )
    })?;

    // Download and extract the tar.gz archive
    let response = ureq::get(&url)
        .config()
        .timeout_connect(Some(std::time::Duration::from_secs(30)))
        .timeout_recv_response(Some(std::time::Duration::from_secs(30)))
        .build()
        .call()
        .map_err(|e| SandboxError::DownloadError(e.to_string()))?;

    let decoder = flate2::read::GzDecoder::new(response.into_body().into_reader());
    let mut archive = tar::Archive::new(decoder);

    let dest = download_path(version).join("near-sandbox");

    for entry in archive.entries().map_err(install_error)? {
        let mut entry = entry.map_err(install_error)?;
        let path = entry.path().map_err(install_error)?;

        if path.file_name() == Some(std::ffi::OsStr::new("near-sandbox"))
            && entry.header().entry_type().is_file()
        {
            // Unpack to a temporary file first, then atomically rename into place.
            // This prevents a partial file from being treated as a valid binary
            // if extraction is interrupted (e.g. network drop, disk full).
            let tmp_dest = dest.with_extension("tmp");
            entry.unpack(&tmp_dest).map_err(install_error)?;

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&tmp_dest, std::fs::Permissions::from_mode(0o755))
                    .map_err(SandboxError::FileError)?;
            }

            std::fs::rename(&tmp_dest, &dest).map_err(SandboxError::FileError)?;

            return Ok(dest);
        }
    }

    Err(SandboxError::InstallError(
        "near-sandbox binary not found in archive".to_owned(),
    ))
}

/// Wraps an I/O error into [`SandboxError::InstallError`] together with its `source()` chain.
/// `tar` errors only display *what* failed (`failed to unpack ...`); the actual cause
/// (e.g. a truncated download or a full disk) is buried in the source.
fn install_error(err: std::io::Error) -> SandboxError {
    let causes: String = std::iter::successors(err.source(), |&e| e.source())
        .map(|e| format!(": {e}"))
        .collect();
    SandboxError::InstallError(format!("{err}{causes}"))
}

fn installable(bin_path: &Path) -> Result<Option<std::fs::File>, SandboxError> {
    // Sandbox bin already exists
    if bin_path.exists() {
        return Ok(None);
    }

    let mut lockpath = bin_path.to_path_buf();
    lockpath.set_extension("lock");

    // Acquire the lockfile
    let lockfile = File::create(lockpath).map_err(SandboxError::FileError)?;
    lockfile.lock_exclusive().map_err(SandboxError::FileError)?;

    // Check again after acquiring if no one has written to the dest path
    if bin_path.exists() {
        Ok(None)
    } else {
        Ok(Some(lockfile))
    }
}

fn normalize_name(input: &str) -> String {
    input.replace('/', "_")
}

// Returns a path to the binary in the form of: `{home}/.near/near-sandbox-{version}` || `{$OUT_DIR}/.near/near-sandbox-{version}`
fn download_path(version: &str) -> PathBuf {
    #[cfg(feature = "global_install")]
    let mut out = dirs_next::home_dir().expect("could not retrieve home_dir");
    #[cfg(not(feature = "global_install"))]
    let mut out = PathBuf::from(env!("OUT_DIR"));

    out.push(".near");
    out.push(format!("near-sandbox-{}", normalize_name(version)));
    if !out.exists() {
        std::fs::create_dir_all(&out).expect("could not create download path");
    }

    out
}

fn bin_path_with_override(
    version: &str,
    override_path: Option<&Path>,
) -> Result<PathBuf, SandboxError> {
    if let Some(path) = override_path {
        if !path.exists() {
            return Err(SandboxError::BinaryError(format!(
                "{} does not exists",
                path.display()
            )));
        }
        return Ok(path.to_path_buf());
    }

    let mut buf = download_path(version);
    buf.push("near-sandbox");

    Ok(buf)
}

fn ensure_sandbox_bin_with_version<F>(version: &str, installer: F) -> Result<PathBuf, SandboxError>
where
    F: FnOnce(&str) -> Result<PathBuf, SandboxError>,
{
    let override_path = std::env::var_os("NEAR_SANDBOX_BIN_PATH").map(PathBuf::from);
    ensure_sandbox_bin_with_version_with_override(version, override_path.as_deref(), installer)
}

fn ensure_sandbox_bin_with_version_with_override<F>(
    version: &str,
    override_path: Option<&Path>,
    installer: F,
) -> Result<PathBuf, SandboxError>
where
    F: FnOnce(&str) -> Result<PathBuf, SandboxError>,
{
    let mut bin_path = bin_path_with_override(version, override_path)?;
    if let Some(lockfile) = installable(&bin_path)? {
        bin_path = installer(version)?;
        FileExt::unlock(&lockfile).map_err(SandboxError::FileError)?;
    }

    Ok(bin_path)
}

fn log_vars() -> Vec<(String, String)> {
    let mut vars = Vec::new();
    if let Ok(val) = std::env::var("NEAR_SANDBOX_LOG") {
        vars.push(("RUST_LOG".into(), val));
    }
    if let Ok(val) = std::env::var("NEAR_SANDBOX_LOG_STYLE") {
        vars.push(("RUST_LOG_STYLE".into(), val));
    }
    vars
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command as ProcessCommand;
    use std::sync::{Arc, Mutex};
    use std::thread;

    #[derive(Debug, thiserror::Error)]
    #[error("failed to unpack")]
    struct Wrapped(#[source] std::io::Error);

    #[test]
    fn install_error_includes_source_chain() {
        let err =
            std::io::Error::other(Wrapped(std::io::Error::other("incomplete deflate stream")));
        assert_eq!(
            install_error(err).to_string(),
            "Install error: failed to unpack: incomplete deflate stream"
        );
    }

    #[test]
    fn incompatibility_hint_uses_highest_glibc_requirement() {
        let hint = incompatibility_hint("GLIBC_2.38 GLIBC_2.4 GLIBC_2.39").unwrap();
        assert!(hint.contains("glibc 2.39 or newer (e.g. Ubuntu 24.04+)"));

        let hint = incompatibility_hint("version `GLIBC_2.34' not found").unwrap();
        assert!(hint.contains("glibc 2.34 or newer (e.g. Ubuntu 22.04+)"));

        let hint = incompatibility_hint("version `GLIBC_2.31' not found").unwrap();
        assert!(hint.contains("glibc 2.31 or newer (e.g. Ubuntu 20.04+)"));

        let hint = incompatibility_hint("version `GLIBC_2.41' not found").unwrap();
        assert!(hint.contains("glibc 2.41 or newer"));
        assert!(!hint.contains("Ubuntu"));

        assert_eq!(incompatibility_hint("startup failed"), None);
    }

    #[test]
    fn spawn_error_adds_guidance_for_missing_loaders_and_exec_format_errors() {
        let binary = tempfile::NamedTempFile::new().unwrap();
        let missing_loader = spawn_error(
            binary.path(),
            std::io::Error::new(std::io::ErrorKind::NotFound, "missing interpreter"),
        );
        assert!(matches!(missing_loader, SandboxError::SandboxSpawnError(_)));

        let exec_format = spawn_error(
            binary.path(),
            std::io::Error::from_raw_os_error(libc::ENOEXEC),
        );
        assert!(matches!(exec_format, SandboxError::SandboxSpawnError(_)));

        let missing_dir = tempfile::tempdir().unwrap();
        let missing_binary = missing_dir.path().join("missing-binary");
        let not_found = spawn_error(
            &missing_binary,
            std::io::Error::new(std::io::ErrorKind::NotFound, "missing binary"),
        );
        assert!(matches!(not_found, SandboxError::RuntimeError(_)));
    }

    const PRODUCTION_INSTALL_CHILD: &str = "NEAR_SANDBOX_PRODUCTION_INSTALL_CHILD";

    /// `download_path` creates the version directory as a side effect of
    /// resolving a path, so resolving a made-up version leaves an empty
    /// directory behind — under `global_install` that is the real `~/.near`.
    /// Remove it again, but only while it is still empty, so a directory that
    /// holds an actual downloaded binary is never touched.
    struct VersionDirGuard {
        dir: PathBuf,
    }

    impl VersionDirGuard {
        fn of(bin_path: &Path) -> Self {
            Self {
                dir: bin_path
                    .parent()
                    .expect("resolved binary path has a parent directory")
                    .to_path_buf(),
            }
        }
    }

    impl Drop for VersionDirGuard {
        fn drop(&mut self) {
            if let Ok(mut entries) = std::fs::read_dir(&self.dir) {
                if entries.next().is_none() {
                    let _ = std::fs::remove_dir(&self.dir);
                }
            }
        }
    }

    struct LockFileGuard {
        path: PathBuf,
    }

    impl LockFileGuard {
        fn of(bin_path: &Path) -> Self {
            let mut path = bin_path.to_path_buf();
            path.set_extension("lock");
            Self { path }
        }
    }

    impl Drop for LockFileGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    #[test]
    fn bin_path_resolves_independently_per_version_without_override() {
        let path_a = bin_path_with_override("version-a", None).expect("resolves for version a");
        let path_b = bin_path_with_override("version-b", None).expect("resolves for version b");
        let _dir_a = VersionDirGuard::of(&path_a);
        let _dir_b = VersionDirGuard::of(&path_b);

        assert_ne!(path_a, path_b);
        assert_eq!(path_a.file_name().unwrap(), "near-sandbox");
        assert_eq!(path_b.file_name().unwrap(), "near-sandbox");
        assert!(path_a.to_string_lossy().contains("version-a"));
        assert!(path_b.to_string_lossy().contains("version-b"));
    }

    #[test]
    fn bin_path_returns_explicit_override_when_file_exists() {
        let tmp = tempfile::NamedTempFile::new().expect("create temp file");

        let resolved =
            bin_path_with_override("any-version", Some(tmp.path())).expect("resolves via override");
        assert_eq!(resolved, tmp.path());
    }

    #[test]
    fn bin_path_errors_when_explicit_override_points_to_missing_file() {
        let missing = std::env::temp_dir().join("near-sandbox-rs-test-does-not-exist");

        let result = bin_path_with_override("any-version", Some(&missing));
        assert!(matches!(result, Err(SandboxError::BinaryError(_))));
    }

    #[test]
    fn check_for_version_returns_explicit_override() {
        let tmp = tempfile::NamedTempFile::new().expect("create temp file");

        let resolved = check_for_version_with_override("any-version", Some(tmp.path()))
            .expect("resolves via override");
        assert_eq!(resolved, Some(tmp.path().to_path_buf()));
    }

    fn fake_installer(
        output_dir: PathBuf,
        installed_versions: Arc<Mutex<Vec<String>>>,
    ) -> impl FnOnce(&str) -> Result<PathBuf, SandboxError> {
        move |version| {
            installed_versions.lock().unwrap().push(version.to_owned());
            let path = output_dir.join(format!("near-sandbox-{version}"));
            std::fs::write(&path, version).map_err(SandboxError::FileError)?;
            Ok(path)
        }
    }

    #[test]
    fn ensure_installs_sequential_versions_without_override() {
        let output_dir = tempfile::tempdir().expect("create installer output directory");
        let installed_versions = Arc::new(Mutex::new(Vec::new()));
        let versions = [
            format!("test-sequential-a-{}", std::process::id()),
            format!("test-sequential-b-{}", std::process::id()),
        ];
        let expected_bin_paths = versions
            .iter()
            .map(|version| bin_path_with_override(version, None).expect("resolve version path"))
            .collect::<Vec<_>>();
        let _version_dirs = expected_bin_paths
            .iter()
            .map(|path| VersionDirGuard::of(path))
            .collect::<Vec<_>>();
        let _lock_files = expected_bin_paths
            .iter()
            .map(|path| LockFileGuard::of(path))
            .collect::<Vec<_>>();

        let installed_path_a = ensure_sandbox_bin_with_version_with_override(
            &versions[0],
            None,
            fake_installer(
                output_dir.path().to_path_buf(),
                Arc::clone(&installed_versions),
            ),
        )
        .expect("install first missing version");
        let installed_path_b = ensure_sandbox_bin_with_version_with_override(
            &versions[1],
            None,
            fake_installer(
                output_dir.path().to_path_buf(),
                Arc::clone(&installed_versions),
            ),
        )
        .expect("install second missing version");

        assert_ne!(installed_path_a, installed_path_b);
        assert_eq!(
            std::fs::read_to_string(&installed_path_a).unwrap(),
            versions[0]
        );
        assert_eq!(
            std::fs::read_to_string(&installed_path_b).unwrap(),
            versions[1]
        );
        assert_eq!(*installed_versions.lock().unwrap(), versions);
    }

    #[test]
    fn ensure_keeps_explicit_override() {
        let tmp = tempfile::NamedTempFile::new().expect("create override file");

        let resolved =
            ensure_sandbox_bin_with_version_with_override("any-version", Some(tmp.path()), |_| {
                Err(SandboxError::InstallError(
                    "installer should not be called for an override".to_owned(),
                ))
            })
            .expect("resolve explicit override");

        assert_eq!(resolved, tmp.path());
    }

    #[test]
    fn ensure_installs_concurrent_versions_independently() {
        let output_dir = tempfile::tempdir().expect("create installer output directory");
        let installed_versions = Arc::new(Mutex::new(Vec::new()));
        let versions = [
            format!("test-concurrent-a-{}", std::process::id()),
            format!("test-concurrent-b-{}", std::process::id()),
        ];
        let expected_bin_paths = versions
            .iter()
            .map(|version| bin_path_with_override(version, None).expect("resolve version path"))
            .collect::<Vec<_>>();
        let _version_dirs = expected_bin_paths
            .iter()
            .map(|path| VersionDirGuard::of(path))
            .collect::<Vec<_>>();
        let _lock_files = expected_bin_paths
            .iter()
            .map(|path| LockFileGuard::of(path))
            .collect::<Vec<_>>();

        let handles = versions.iter().cloned().map(|version| {
            let output_dir = output_dir.path().to_path_buf();
            let installed_versions = Arc::clone(&installed_versions);
            thread::spawn(move || {
                ensure_sandbox_bin_with_version_with_override(
                    &version,
                    None,
                    fake_installer(output_dir, installed_versions),
                )
                .expect("install missing version")
            })
        });
        let installed_paths = handles
            .map(|handle| handle.join().expect("installer thread completes"))
            .collect::<Vec<_>>();

        assert_ne!(installed_paths[0], installed_paths[1]);
        assert_eq!(
            installed_paths
                .iter()
                .map(|path| std::fs::read_to_string(path).unwrap())
                .collect::<Vec<_>>(),
            versions
        );
        let mut recorded_versions = installed_versions.lock().unwrap().clone();
        recorded_versions.sort();
        let mut expected_versions = versions.to_vec();
        expected_versions.sort();
        assert_eq!(recorded_versions, expected_versions);
    }

    #[test]
    fn production_wrapper_preserves_env_in_child_process() {
        let output = ProcessCommand::new(std::env::current_exe().expect("locate test binary"))
            .arg("--exact")
            .arg("runner::tests::production_wrapper_installs_without_env_mutation_child")
            .arg("--nocapture")
            .env_remove("NEAR_SANDBOX_BIN_PATH")
            .env(PRODUCTION_INSTALL_CHILD, "1")
            .output()
            .expect("run production wrapper child test");

        assert!(
            output.status.success(),
            "child test failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn production_wrapper_installs_without_env_mutation_child() {
        if std::env::var_os(PRODUCTION_INSTALL_CHILD).as_deref() != Some(std::ffi::OsStr::new("1"))
        {
            return;
        }

        assert!(std::env::var_os("NEAR_SANDBOX_BIN_PATH").is_none());

        let output_dir = tempfile::tempdir().expect("create installer output directory");
        let installed_versions = Arc::new(Mutex::new(Vec::new()));
        let versions = [
            format!("test-production-a-{}", std::process::id()),
            format!("test-production-b-{}", std::process::id()),
        ];
        let expected_bin_paths = versions
            .iter()
            .map(|version| bin_path_with_override(version, None).expect("resolve version path"))
            .collect::<Vec<_>>();
        let _version_dirs = expected_bin_paths
            .iter()
            .map(|path| VersionDirGuard::of(path))
            .collect::<Vec<_>>();
        let _lock_files = expected_bin_paths
            .iter()
            .map(|path| LockFileGuard::of(path))
            .collect::<Vec<_>>();

        let installed_path_a = ensure_sandbox_bin_with_version(
            &versions[0],
            fake_installer(
                output_dir.path().to_path_buf(),
                Arc::clone(&installed_versions),
            ),
        )
        .expect("install first missing version");
        assert!(std::env::var_os("NEAR_SANDBOX_BIN_PATH").is_none());

        let installed_path_b = ensure_sandbox_bin_with_version(
            &versions[1],
            fake_installer(
                output_dir.path().to_path_buf(),
                Arc::clone(&installed_versions),
            ),
        )
        .expect("install second missing version");
        assert!(std::env::var_os("NEAR_SANDBOX_BIN_PATH").is_none());

        assert_ne!(installed_path_a, installed_path_b);
        assert_eq!(*installed_versions.lock().unwrap(), versions);
    }
}
