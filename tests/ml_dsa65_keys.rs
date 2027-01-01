//! ML-DSA-65 (post-quantum) full access keys on sandbox accounts.
#![cfg(feature = "generate")]

use near_sandbox::{GenesisAccount, Sandbox, SandboxConfig, random_ml_dsa65_key_pair};
use serde_json::{Value, json};

/// Looks up `public_key` on `account_id` and returns its permission.
async fn access_key_permission(rpc_addr: &str, account_id: &str, public_key: &str) -> Value {
    let rpc_addr = rpc_addr.to_string();
    let request = json!({
        "jsonrpc": "2.0",
        "id": "0",
        "method": "query",
        "params": {
            "request_type": "view_access_key",
            "finality": "optimistic",
            "account_id": account_id,
            "public_key": public_key,
        },
    });

    tokio::task::spawn_blocking(move || {
        let response: Value = ureq::post(&rpc_addr)
            .send_json(&request)
            .expect("RPC request should succeed")
            .into_body()
            .read_json()
            .expect("RPC response should be JSON");
        response["result"]["permission"].clone()
    })
    .await
    .expect("RPC task should not panic")
}

#[tokio::test]
async fn ml_dsa65_key_on_genesis_account() {
    let alice =
        GenesisAccount::default_with_name("alice".parse().unwrap()).with_random_ml_dsa65_key();
    let sandbox = Sandbox::start_sandbox_with_config(SandboxConfig {
        additional_accounts: vec![alice.clone()],
        ..Default::default()
    })
    .await
    .unwrap();

    assert_eq!(
        access_key_permission(&sandbox.rpc_addr, "alice", &alice.public_key).await,
        "FullAccess"
    );
}

#[tokio::test]
async fn ml_dsa65_key_type_ignores_case() {
    let (private_key, public_key) = random_ml_dsa65_key_pair();
    let sandbox = Sandbox::start_sandbox_with_config(SandboxConfig {
        additional_accounts: vec![GenesisAccount {
            account_id: "alice".parse().unwrap(),
            private_key,
            public_key: public_key.replacen("ml-dsa-65:", "ML-DSA-65:", 1),
            ..Default::default()
        }],
        ..Default::default()
    })
    .await
    .unwrap();

    assert_eq!(
        access_key_permission(&sandbox.rpc_addr, "alice", &public_key).await,
        "FullAccess"
    );
}

#[tokio::test]
async fn ml_dsa65_key_on_created_account() {
    let sandbox = Sandbox::start_sandbox().await.unwrap();
    let (_, public_key) = random_ml_dsa65_key_pair();

    sandbox
        .create_account("bob.sandbox".parse().unwrap())
        .public_key(public_key.clone())
        .send()
        .await
        .unwrap();

    assert_eq!(
        access_key_permission(&sandbox.rpc_addr, "bob.sandbox", &public_key).await,
        "FullAccess"
    );
}
