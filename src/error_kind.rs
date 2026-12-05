#[derive(thiserror::Error, Debug)]
#[non_exhaustive]
pub enum SandboxError {
    #[error("{0}")]
    SandboxConfigError(#[from] SandboxConfigError),

    #[error("{0}")]
    TcpError(#[from] TcpError),

    #[error("Error while performing r/w operations on the file: {0}")]
    FileError(std::io::Error),

    #[error("Runtime error: {0}")]
    RuntimeError(std::io::Error),

    #[error("Could not execute sandbox binary: {0}")]
    SandboxSpawnError(String),

    #[error("Error while trying to shutdown the sandbox: {0}")]
    ShutdownError(std::io::Error),

    #[error("Timeout: Sandbox didn't start within provided timeout")]
    TimeoutError,

    #[error("Sandbox process exited before it was ready: {0}")]
    SandboxExited(String),

    #[error("Could not start sandbox: Failed to bind to available ports after {0} retries.")]
    SandboxStartupRetriesExhausted(usize),

    #[error("Error resolving binary: {0}")]
    BinaryError(String),

    #[error("Download error: {0}")]
    DownloadError(String),

    #[error("Install error: {0}")]
    InstallError(String),

    #[error("Sandbox init failed: {0}")]
    SandboxInitError(String),

    #[error("Verification error: {0}")]
    SandboxVerificationError(String),

    #[error("Unsupported platform: {0}")]
    UnsupportedPlatformError(String),
}

#[derive(thiserror::Error, Debug)]
pub enum SandboxRpcError {
    #[error("Request error: {0}")]
    RequestError(#[from] Box<ureq::Error>),

    #[error("Unexpected response from the RPC")]
    UnexpectedResponse,

    #[error("Sandbox RPC error: {0}")]
    SandboxRpcError(String),
}

impl From<ureq::Error> for SandboxRpcError {
    fn from(error: ureq::Error) -> Self {
        Self::RequestError(Box::new(error))
    }
}

#[derive(thiserror::Error, Debug)]
#[non_exhaustive]
pub enum TcpError {
    #[error("Error while creating a socket")]
    SocketCreationError,

    #[error("Error while requesting socket to reuse address")]
    SocketSetReuseAddrError,

    #[error("Error while binding socket to a port {0}: {1}")]
    BindError(u16, std::io::Error),

    #[error("Error while getting local address: {0}")]
    LocalAddrError(std::io::Error),

    #[error("Error while locking port file: {0}")]
    LockingError(std::io::Error),
}

#[derive(thiserror::Error, Debug)]
pub enum SandboxConfigError {
    #[error("Error while performing r/w on config file: {0}")]
    FileError(std::io::Error),

    #[error("Error while parsing config file: {0}")]
    JsonParseError(#[from] serde_json::Error),

    #[error("Invalid environment variables: {0}")]
    EnvParseError(String),
}
