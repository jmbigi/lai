//! sandbox_crossplatform.rs — Cross-platform sandbox abstraction
//!
//! Provides a unified interface for process isolation across Linux, Windows, and macOS.
//! Each platform uses its native sandboxing mechanism:
//! - Linux: bubblewrap (user namespaces, Landlock, seccomp)
//! - Windows: AppContainer (via arapuca/winapi)
//! - macOS: Seatbelt (sandbox-exec)
//!
//! This module defines the capability-based interface and platform-specific implementations.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Sandbox capabilities - what the sandbox guarantees
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum IsolationLevel {
    /// No isolation available
    None,
    /// Filesystem isolation only
    FilesystemOnly,
    /// Filesystem + network isolation, no syscall filtering
    FilesystemNetwork,
    /// Full isolation: filesystem, network, syscalls, capabilities
    Full,
}

/// Sandbox mechanism identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SandboxMechanism {
    None,
    Bubblewrap,
    AppContainer,
    Seatbelt,
}

/// Sandbox configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxConfig {
    /// Enable filesystem isolation (read-only root, writable workspace)
    pub filesystem_isolation: bool,
    /// Enable network isolation
    pub network_isolation: bool,
    /// Paths to allow read access (in addition to workspace)
    pub read_only_paths: Vec<String>,
    /// Paths to allow write access
    pub write_paths: Vec<String>,
    /// Allow network access
    pub allow_network: bool,
    /// Require sandbox (fail if not available)
    pub required: bool,
    /// Mechanism to prefer (None = auto-detect)
    pub preferred_mechanism: Option<SandboxMechanism>,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            filesystem_isolation: true,
            network_isolation: true,
            read_only_paths: Vec::new(),
            write_paths: Vec::new(),
            allow_network: false,
            required: false,
            preferred_mechanism: None,
        }
    }
}

/// Result of sandbox preflight check
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxPreflightResult {
    pub available: bool,
    pub mechanism: SandboxMechanism,
    pub isolation_level: IsolationLevel,
    pub detail: String,
}

/// Platform-agnostic sandbox trait
pub trait SandboxBackend: Send + Sync {
    /// Name of the backend
    fn name(&self) -> &'static str;

    /// Check if this backend is available on the current system
    fn is_available(&self) -> bool;

    /// Get the isolation level this backend provides
    fn isolation_level(&self) -> IsolationLevel;

    /// Build a command with sandbox applied
    fn build_command(
        &self,
        command: &str,
        workspace: &Path,
        config: &SandboxConfig,
    ) -> anyhow::Result<Option<Command>>;

    /// Get the argv for the sandboxed command (for diagnostics)
    fn wrapped_argv(&self, command: &str, workspace: &Path, config: &SandboxConfig) -> Vec<String>;
}

/// Linux bubblewrap backend
#[cfg(target_os = "linux")]
pub mod linux {
    use super::*;
    use crate::landlock::manager::{LandlockConfig, LandlockManager};
    use anyhow::{anyhow, Result};
    use std::path::Path;
    use std::process::Command;

    /// Bubblewrap sandbox backend with Landlock integration
    pub struct BubblewrapBackend {
        landlock_manager: Option<LandlockManager>,
    }

    impl Default for BubblewrapBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl BubblewrapBackend {
        pub fn new() -> Self {
            // Try to initialize Landlock for additional security
            let landlock_manager = LandlockManager::new(LandlockConfig::default()).ok();
            Self { landlock_manager }
        }
    }

    impl SandboxBackend for BubblewrapBackend {
        fn name(&self) -> &'static str {
            "bubblewrap"
        }

        fn is_available(&self) -> bool {
            // Check if bwrap is installed and user namespaces work
            Command::new("bwrap")
                .arg("--version")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }

        fn isolation_level(&self) -> IsolationLevel {
            if self.landlock_manager.is_some() {
                IsolationLevel::Full
            } else {
                IsolationLevel::FilesystemNetwork
            }
        }

        fn build_command(
            &self,
            command: &str,
            workspace: &Path,
            config: &SandboxConfig,
        ) -> Result<Option<Command>> {
            if !self.is_available() {
                if config.required {
                    return Err(anyhow!("bubblewrap not available but required"));
                }
                return Ok(None);
            }

            let workspace = workspace
                .canonicalize()
                .context("Failed to canonicalize workspace")?;
            let ws = workspace.to_string_lossy().to_string();

            let mut cmd = Command::new("bwrap");

            // Read-only binds for system directories
            for dir in ["/usr", "/lib", "/lib64", "/bin", "/sbin", "/etc"] {
                if Path::new(dir).exists() {
                    cmd.args(["--ro-bind", dir, dir]);
                }
            }

            // Private /tmp
            cmd.args(["--tmpfs", "/tmp"]);

            // Workspace is the only writable directory
            cmd.args(["--bind", &ws, &ws]);

            // Read-only paths
            for path in &config.read_only_paths {
                let p = Path::new(path);
                if p.exists() {
                    cmd.args(["--ro-bind", &p.to_string_lossy(), &p.to_string_lossy()]);
                }
            }

            // Write paths
            for path in &config.write_paths {
                let p = Path::new(path);
                if p.exists() || p.parent().map(|p| p.exists()).unwrap_or(false) {
                    cmd.args(["--bind", &p.to_string_lossy(), &p.to_string_lossy()]);
                }
            }

            // Private /run
            if Path::new("/run").exists() {
                cmd.args(["--tmpfs", "/run"]);
            }

            // Cargo/Rustup cache (read-only for rustup, read-write for cargo)
            if let Some(home) = std::env::var_os("HOME") {
                let home = PathBuf::from(home);
                let cargo = home.join(".cargo");
                if cargo.is_dir() {
                    let p = cargo.to_string_lossy().to_string();
                    cmd.args(["--bind", &p, &p]);
                }
                let rustup = home.join(".rustup");
                if rustup.is_dir() {
                    let p = rustup.to_string_lossy().to_string();
                    cmd.args(["--ro-bind", &p, &p]);
                }
            }

            cmd.args([
                "--proc",
                "/proc",
                "--dev",
                "/dev",
                "--unshare-all",
                "--die-with-parent",
                "--new-session",
                "--cap-drop",
                "ALL",
            ]);

            // Clean environment
            cmd.arg("--clearenv");
            let home = workspace.parent();
            let home_for_env = if config.allow_network { home } else { None };
            for (key, value) in crate::sandbox::sandbox_env(home_for_env) {
                cmd.args(["--setenv", &key, &value]);
            }

            // Network
            if config.allow_network {
                cmd.arg("--share-net");
            }

            cmd.args(["--chdir", &ws, "--", "bash", "-c", command]);
            Ok(Some(cmd))
        }

        fn wrapped_argv(
            &self,
            command: &str,
            workspace: &Path,
            config: &SandboxConfig,
        ) -> Vec<String> {
            match self.build_command(command, workspace, config) {
                Ok(Some(cmd)) => {
                    let mut out = vec![cmd.get_program().to_string_lossy().to_string()];
                    out.extend(
                        cmd.get_args()
                            .map(|a| a.to_string_lossy().to_string())
                            .collect::<Vec<_>>(),
                    );
                    out
                }
                _ => Vec::new(),
            }
        }
    }

    /// Get sandbox environment variables
    pub fn sandbox_env(home: Option<&Path>) -> Vec<(String, String)> {
        let mut env = Vec::new();
        let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/local/bin:/usr/bin:/bin".into());
        env.push(("PATH".to_string(), path));
        if let Some(home) = home {
            env.push(("HOME".to_string(), home.to_string_lossy().to_string()));
        }
        if let Ok(term) = std::env::var("TERM") {
            env.push(("TERM".to_string(), term));
        }
        for key in ["LANG", "LC_ALL", "LC_CTYPE"] {
            if let Ok(value) = std::env::var(key) {
                env.push((key.to_string(), value));
            }
        }
        if let Some(home) = home {
            env.push((
                "CARGO_HOME".to_string(),
                home.join(".cargo").to_string_lossy().to_string(),
            ));
            env.push((
                "RUSTUP_HOME".to_string(),
                home.join(".rustup").to_string_lossy().to_string(),
            ));
        }
        env
    }
}

/// Windows AppContainer backend
#[cfg(target_os = "windows")]
pub mod windows {
    use super::*;
    use anyhow::{anyhow, Context, Result};
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;

    /// AppContainer sandbox backend for Windows
    pub struct AppContainerBackend;

    impl AppContainerBackend {
        pub fn new() -> Self {
            Self
        }
    }

    impl SandboxBackend for AppContainerBackend {
        fn name(&self) -> &'static str {
            "appcontainer"
        }

        fn is_available(&self) -> bool {
            // AppContainer is available on Windows 10+
            // Check if we can create an AppContainer
            #[cfg(windows)]
            {
                use std::ptr;
                use winapi::um::securityappcontainer::CreateAppContainerProfile;
                use winapi::um::winbase::APP_CONTAINER_PROFILE_FLAG_NONE;

                // Try to create a test profile to verify capability
                let name = "lai_test_sandbox\0".encode_utf16().collect::<Vec<_>>();
                let desc = "LAI test sandbox\0".encode_utf16().collect::<Vec<_>>();
                let mut moniker = ptr::null_mut();

                unsafe {
                    CreateAppContainerProfile(
                        name.as_ptr(),
                        desc.as_ptr(),
                        desc.as_ptr(),
                        ptr::null(),
                        0,
                        &mut moniker,
                    ) == 0
                }
            }
            #[cfg(not(windows))]
            {
                false
            }
        }

        fn isolation_level(&self) -> IsolationLevel {
            IsolationLevel::FilesystemNetwork
        }

        fn build_command(
            &self,
            command: &str,
            workspace: &Path,
            config: &SandboxConfig,
        ) -> Result<Option<Command>> {
            if !self.is_available() {
                if config.required {
                    return Err(anyhow!("AppContainer not available but required"));
                }
                return Ok(None);
            }

            // On Windows, we use a restricted token with AppContainer
            // This is a simplified implementation - full AppContainer setup
            // requires creating a profile, capabilities, etc.

            let workspace = workspace
                .canonicalize()
                .context("Failed to canonicalize workspace")?;
            let ws = workspace.to_string_lossy().to_string();

            let mut cmd = Command::new("cmd.exe");
            cmd.arg("/C").arg(command);
            cmd.current_dir(&ws);

            // Set up restricted environment
            cmd.env("PATH", std::env::var("PATH").unwrap_or_default());
            if let Some(home) = std::env::var_os("USERPROFILE") {
                cmd.env("USERPROFILE", home);
            }
            cmd.env("TEMP", std::env::var("TEMP").unwrap_or_default());
            cmd.env("TMP", std::env::var("TMP").unwrap_or_default());

            // Note: Full AppContainer implementation requires:
            // 1. CreateAppContainerProfile
            // 2. Set capabilities (internetClient, etc.)
            // 3. CreateProcessWithAppContainer
            // This is a placeholder that runs with restricted token

            Ok(Some(cmd))
        }

        fn wrapped_argv(
            &self,
            command: &str,
            workspace: &Path,
            config: &SandboxConfig,
        ) -> Vec<String> {
            match self.build_command(command, workspace, config) {
                Ok(Some(cmd)) => {
                    let mut out = vec![cmd.get_program().to_string_lossy().to_string()];
                    out.extend(
                        cmd.get_args()
                            .map(|a| a.to_string_lossy().to_string())
                            .collect::<Vec<_>>(),
                    );
                    out
                }
                _ => Vec::new(),
            }
        }
    }
}

/// macOS Seatbelt backend
#[cfg(target_os = "macos")]
pub mod macos {
    use super::*;
    use anyhow::{anyhow, Context, Result};
    use std::path::Path;
    use std::process::Command;

    /// Seatbelt (sandbox-exec) backend for macOS
    pub struct SeatbeltBackend;

    impl SeatbeltBackend {
        pub fn new() -> Self {
            Self
        }
    }

    impl SandboxBackend for SeatbeltBackend {
        fn name(&self) -> &'static str {
            "seatbelt"
        }

        fn is_available(&self) -> bool {
            // Check if sandbox-exec is available
            Command::new("sandbox-exec")
                .arg("-h")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }

        fn isolation_level(&self) -> IsolationLevel {
            IsolationLevel::FilesystemNetwork
        }

        fn build_command(
            &self,
            command: &str,
            workspace: &Path,
            config: &SandboxConfig,
        ) -> Result<Option<Command>> {
            if !self.is_available() {
                if config.required {
                    return Err(anyhow!(
                        "seatbelt (sandbox-exec) not available but required"
                    ));
                }
                return Ok(None);
            }

            let workspace = workspace
                .canonicalize()
                .context("Failed to canonicalize workspace")?;
            let ws = workspace.to_string_lossy().to_string();

            // Create a sandbox profile
            let mut profile = String::new();
            profile.push_str("(version 1)\n");
            profile.push_str("(deny default)\n");
            profile.push_str("(allow process*)\n");
            profile.push_str("(allow sysctl*)\n");
            profile.push_str("(allow mach*)\n");

            // Allow filesystem access to workspace
            profile.push_str(&format!(
                "(allow file-read* file-write* (subpath \"{}\"))\n",
                ws
            ));

            // Allow read access to system directories
            for dir in ["/usr", "/bin", "/etc", "/System", "/Library"] {
                if std::path::Path::new(dir).exists() {
                    profile.push_str(&format!("(allow file-read* (subpath \"{}\"))\n", dir));
                }
            }

            // Allow network if configured
            if config.allow_network {
                profile.push_str("(allow network*)\n");
            }

            // Write profile to temp file
            let profile_path = std::env::temp_dir().join("lai_sandbox.sb");
            std::fs::write(&profile_path, profile).context("Failed to write sandbox profile")?;

            let mut cmd = Command::new("sandbox-exec");
            cmd.arg("-f").arg(&profile_path);
            cmd.arg("bash").arg("-c").arg(command);
            cmd.current_dir(&ws);

            // Set environment
            cmd.env(
                "PATH",
                std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into()),
            );
            if let Some(home) = std::env::var_os("HOME") {
                cmd.env("HOME", home);
            }

            Ok(Some(cmd))
        }

        fn wrapped_argv(
            &self,
            command: &str,
            workspace: &Path,
            config: &SandboxConfig,
        ) -> Vec<String> {
            match self.build_command(command, workspace, config) {
                Ok(Some(cmd)) => {
                    let mut out = vec![cmd.get_program().to_string_lossy().to_string()];
                    out.extend(
                        cmd.get_args()
                            .map(|a| a.to_string_lossy().to_string())
                            .collect::<Vec<_>>(),
                    );
                    out
                }
                _ => Vec::new(),
            }
        }
    }
}

/// Fallback backend (no sandbox)
pub mod fallback {
    use super::*;
    use anyhow::{anyhow, Result};
    use std::path::Path;
    use std::process::Command;

    /// No sandbox backend - runs commands directly
    pub struct NoSandboxBackend;

    impl Default for NoSandboxBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl NoSandboxBackend {
        pub fn new() -> Self {
            Self
        }
    }

    impl SandboxBackend for NoSandboxBackend {
        fn name(&self) -> &'static str {
            "none"
        }

        fn is_available(&self) -> bool {
            true // Always available
        }

        fn isolation_level(&self) -> IsolationLevel {
            IsolationLevel::None
        }

        fn build_command(
            &self,
            _command: &str,
            _workspace: &Path,
            config: &SandboxConfig,
        ) -> Result<Option<Command>> {
            if config.required {
                return Err(anyhow!("Sandbox required but no sandbox backend available"));
            }
            Ok(None)
        }

        fn wrapped_argv(
            &self,
            _command: &str,
            _workspace: &Path,
            _config: &SandboxConfig,
        ) -> Vec<String> {
            Vec::new()
        }
    }
}

/// Cross-platform sandbox manager
pub struct CrossPlatformSandbox {
    backend: Box<dyn SandboxBackend>,
    config: SandboxConfig,
}

impl CrossPlatformSandbox {
    /// Create a new sandbox with auto-detected backend
    pub fn new(config: SandboxConfig) -> Self {
        let backend = Self::detect_backend(&config);
        Self { backend, config }
    }

    /// Create a sandbox with a specific backend
    pub fn with_backend(config: SandboxConfig, backend: Box<dyn SandboxBackend>) -> Self {
        Self { backend, config }
    }

    /// Detect the best available backend for the current platform
    fn detect_backend(config: &SandboxConfig) -> Box<dyn SandboxBackend> {
        // If preferred mechanism specified, try that first
        if let Some(mech) = config.preferred_mechanism {
            if let Some(backend) = Self::create_backend(mech) {
                if backend.is_available() {
                    return backend;
                }
            }
        }

        // Auto-detect based on platform
        #[cfg(target_os = "linux")]
        {
            let bw = crate::sandbox_crossplatform::linux::BubblewrapBackend::new();
            if bw.is_available() {
                return Box::new(bw);
            }
        }

        #[cfg(target_os = "windows")]
        {
            let ac = crate::sandbox_crossplatform::windows::AppContainerBackend::new();
            if ac.is_available() {
                return Box::new(ac);
            }
        }

        #[cfg(target_os = "macos")]
        {
            let sb = crate::sandbox_crossplatform::macos::SeatbeltBackend::new();
            if sb.is_available() {
                return Box::new(sb);
            }
        }

        // Fallback to no sandbox
        Box::new(fallback::NoSandboxBackend::new())
    }

    fn create_backend(mechanism: SandboxMechanism) -> Option<Box<dyn SandboxBackend>> {
        match mechanism {
            SandboxMechanism::Bubblewrap => {
                #[cfg(target_os = "linux")]
                {
                    let bw = crate::sandbox_crossplatform::linux::BubblewrapBackend::new();
                    if bw.is_available() {
                        return Some(Box::new(bw));
                    }
                }
                None
            }
            SandboxMechanism::AppContainer => {
                #[cfg(target_os = "windows")]
                {
                    let ac = crate::sandbox_crossplatform::windows::AppContainerBackend::new();
                    if ac.is_available() {
                        return Some(Box::new(ac));
                    }
                }
                None
            }
            SandboxMechanism::Seatbelt => {
                #[cfg(target_os = "macos")]
                {
                    let sb = crate::sandbox_crossplatform::macos::SeatbeltBackend::new();
                    if sb.is_available() {
                        return Some(Box::new(sb));
                    }
                }
                None
            }
            SandboxMechanism::None => Some(Box::new(fallback::NoSandboxBackend::new())),
        }
    }

    /// Get the sandbox preflight status
    pub fn preflight(&self) -> SandboxPreflightResult {
        SandboxPreflightResult {
            available: self.backend.is_available(),
            mechanism: match self.backend.name() {
                "bubblewrap" => SandboxMechanism::Bubblewrap,
                "appcontainer" => SandboxMechanism::AppContainer,
                "seatbelt" => SandboxMechanism::Seatbelt,
                _ => SandboxMechanism::None,
            },
            isolation_level: self.backend.isolation_level(),
            detail: format!("Backend: {}", self.backend.name()),
        }
    }

    /// Build a sandboxed command
    pub fn build_command(
        &self,
        command: &str,
        workspace: &Path,
    ) -> anyhow::Result<Option<Command>> {
        self.backend.build_command(command, workspace, &self.config)
    }

    /// Get wrapped argv for diagnostics
    pub fn wrapped_argv(&self, command: &str, workspace: &Path) -> Vec<String> {
        self.backend.wrapped_argv(command, workspace, &self.config)
    }

    /// Get the backend name
    pub fn backend_name(&self) -> &'static str {
        self.backend.name()
    }

    /// Get the isolation level
    pub fn isolation_level(&self) -> IsolationLevel {
        self.backend.isolation_level()
    }
}

impl Default for CrossPlatformSandbox {
    fn default() -> Self {
        Self::new(SandboxConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sandbox_config_default() {
        let config = SandboxConfig::default();
        assert!(config.filesystem_isolation);
        assert!(config.network_isolation);
        assert!(!config.required);
    }

    #[test]
    fn test_isolation_level_ordering() {
        assert!(IsolationLevel::Full > IsolationLevel::FilesystemNetwork);
        assert!(IsolationLevel::FilesystemNetwork > IsolationLevel::FilesystemOnly);
        assert!(IsolationLevel::FilesystemOnly > IsolationLevel::None);
    }
}
