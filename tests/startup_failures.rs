#![cfg(unix)]

use near_sandbox::{Sandbox, SandboxConfig};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn write_fake_binary(dir: &Path, name: &str, script: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, script).expect("write fake binary");
    let mut permissions = std::fs::metadata(&path)
        .expect("read fake binary permissions")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&path, permissions).expect("make fake binary executable");
    path
}

#[tokio::test]
async fn reports_initialization_and_startup_process_failures() {
    let binaries = tempfile::tempdir().expect("create fake binary directory");
    let init_failure = write_fake_binary(
        binaries.path(),
        "init-failure",
        r#"#!/bin/sh
echo "boom-init" >&2
exit 1
"#,
    );
    let glibc_failure = write_fake_binary(
        binaries.path(),
        "glibc-failure",
        r#"#!/bin/sh
printf '%s\n' "version \`GLIBC_2.39' not found" >&2
exit 1
"#,
    );
    let missing_interpreter = write_fake_binary(
        binaries.path(),
        "missing-interpreter",
        "#!/nonexistent/interpreter\nexit 0\n",
    );
    let run_counter = binaries.path().join("run-counter");
    let run_failure_script = r#"#!/bin/sh
home="$2"
if [ "$3" = "init" ]; then
  printf '%s\n' '{}' > "$home/config.json"
  printf '%s\n' '{"total_supply":"0","records":[]}' > "$home/genesis.json"
  exit 0
fi
if [ "$3" = "run" ]; then
  echo run >> "__RUN_COUNTER__"
  exit 127
fi
exit 1
"#
    .replace("__RUN_COUNTER__", &run_counter.display().to_string());
    let run_failure = write_fake_binary(binaries.path(), "run-failure", &run_failure_script);
    let mut failures = Vec::new();

    unsafe {
        std::env::set_var("NEAR_SANDBOX_BIN_PATH", init_failure);
    }
    let init_error = Sandbox::start_sandbox_with_config_and_version(
        SandboxConfig::default(),
        "startup-failures-test",
    )
    .await
    .err()
    .map_or_else(
        || "sandbox started unexpectedly".to_owned(),
        |error| error.to_string(),
    );
    if !init_error.starts_with("Sandbox init failed:") || !init_error.contains("boom-init") {
        failures.push(format!("init failure was not surfaced: {init_error}"));
    }

    unsafe {
        std::env::set_var("NEAR_SANDBOX_BIN_PATH", glibc_failure);
    }
    let glibc_error = Sandbox::start_sandbox_with_config_and_version(
        SandboxConfig::default(),
        "startup-failures-test",
    )
    .await
    .err()
    .map_or_else(
        || "sandbox started unexpectedly".to_owned(),
        |error| error.to_string(),
    );
    if !glibc_error.contains("glibc 2.39 or newer")
        || !glibc_error.contains("Ubuntu 24.04")
        || !glibc_error.contains("NEAR_SANDBOX_BIN_PATH")
        || glibc_error.contains("SANDBOX_ARTIFACT_URL")
    {
        failures.push(format!(
            "incompatibility guidance was not surfaced: {glibc_error}"
        ));
    }

    unsafe {
        std::env::set_var("NEAR_SANDBOX_BIN_PATH", missing_interpreter);
    }
    let spawn_error = Sandbox::start_sandbox_with_config_and_version(
        SandboxConfig::default(),
        "startup-failures-test",
    )
    .await
    .err()
    .map_or_else(
        || "sandbox started unexpectedly".to_owned(),
        |error| error.to_string(),
    );
    if !spawn_error.contains("Could not execute sandbox binary")
        || !spawn_error.contains("NEAR_SANDBOX_BIN_PATH")
        || spawn_error.contains("SANDBOX_ARTIFACT_URL")
    {
        failures.push(format!(
            "spawn failure guidance was not surfaced: {spawn_error}"
        ));
    }

    unsafe {
        std::env::set_var("NEAR_SANDBOX_BIN_PATH", run_failure);
        std::env::set_var("NEAR_SANDBOX_PORT_TRANSFER_RETRY", "2");
        std::env::set_var("NEAR_RPC_TIMEOUT_SECS", "10");
    }
    let started = Instant::now();
    let run_error = Sandbox::start_sandbox_with_config_and_version(
        SandboxConfig::default(),
        "startup-failures-test",
    )
    .await
    .err()
    .map_or_else(
        || "sandbox started unexpectedly".to_owned(),
        |error| error.to_string(),
    );
    let elapsed = started.elapsed();
    if !run_error.starts_with("Sandbox process exited before it was ready:")
        || !run_error.contains("127")
    {
        failures.push(format!("early process exit was not surfaced: {run_error}"));
    }
    if run_error.contains("NEAR_SANDBOX_BIN_PATH") {
        failures.push(format!(
            "early process exit unexpectedly included a compatibility hint: {run_error}"
        ));
    }
    if elapsed >= Duration::from_secs(10) {
        failures.push(format!(
            "early process exit took {elapsed:?}, expected less than 10 seconds"
        ));
    }
    let run_count = std::fs::read_to_string(&run_counter)
        .map(|contents| contents.lines().count())
        .unwrap_or_default();
    if run_count != 2 {
        failures.push(format!(
            "fake run binary executed {run_count} times, expected 2"
        ));
    }

    unsafe {
        std::env::remove_var("NEAR_SANDBOX_BIN_PATH");
        std::env::remove_var("NEAR_SANDBOX_PORT_TRANSFER_RETRY");
        std::env::remove_var("NEAR_RPC_TIMEOUT_SECS");
    }

    assert!(
        failures.is_empty(),
        "startup failure checks failed:\n{}",
        failures.join("\n")
    );
}
