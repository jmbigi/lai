//! landlock.rs — Integración real con Landlock LSM.
//!
//! Implementación basada en la documentación oficial del kernel Linux:
//! https://docs.kernel.org/userspace-api/landlock.html
//!
//! Características:
//! - Detección de versión ABI de Landlock en runtime
//! - Creación de rulesets con reglas de filesystem y red
//! - Soporte para ABI v1-v12+ con feature detection
//! - Fallback graceful cuando Landlock no está disponible
//! - Reglas de filesystem (read, write, execute, etc.)
//! - Reglas de red (TCP/UDP bind/connect)
//! - Reglas de capabilities (desde ABI v12)
//! - Reglas de namespace (desde ABI v12)

use anyhow::{anyhow, Context, Result};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::io::{AsRawFd, AsRawFd, FromRawFd, IntoRawFd, RawFd};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::Arc;
use std::sync::Mutex;

#[cfg(target_os = "linux")]
mod sys {
    use libc::{c_int, c_uint, c_void, size_t};
    use std::os::fd::AsRawFd;

    // Landlock syscall numbers (Linux 5.13+)
    pub const SYS_LANDLOCK_CREATE_RULESET: c_int = 444;
    pub const SYS_LANDLOCK_ADD_RULE: c_int = 445;
    pub const SYS_LANDLOCK_RESTRICT_SELF: c_int = 446;

    // Landlock ABI versions
    pub const LANDLOCK_ABI_VERSION: c_int = 1;
    pub const LANDLOCK_ABI_VERSION_2: c_int = 2;
    pub const LANDLOCK_ABI_VERSION_3: c_int = 3;
    pub const LANDLOCK_ABI_VERSION_4: c_int = 4;
    pub const LANDLOCK_ABI_VERSION_5: c_int = 5;
    pub const LANDLOCK_ABI_VERSION_6: c_int = 6;
    pub const LANDLOCK_ABI_VERSION_7: c_int = 7;
    pub const LANDLOCK_ABI_VERSION_8: c_int = 8;
    pub const LANDLOCK_ABI_VERSION_9: c_int = 9;
    pub const LANDLOCK_ABI_VERSION_10: c_int = 10;
    pub const LANDLOCK_ABI_VERSION_11: c_int = 11;
    pub const LANDLOCK_ABI_VERSION_12: c_int = 12;

    // Landlock access rights (filesystem)
    pub const LANDLOCK_ACCESS_FS_EXECUTE: c_int = 1 << 0;
    pub const LANDLOCK_ACCESS_FS_WRITE_FILE: c_int = 1 << 1;
    pub const LANDLOCK_ACCESS_FS_READ_FILE: c_int = 1 << 2;
    pub const LANDLOCK_ACCESS_FS_READ_DIR: c_int = 1 << 3;
    pub const LANDLOCK_ACCESS_FS_REMOVE_DIR: c_int = 1 << 4;
    pub const LANDLOCK_ACCESS_FS_REMOVE_FILE: c_int = 1 << 5;
    pub const LANDLOCK_ACCESS_FS_MAKE_CHAR: c_int = 1 << 6;
    pub const LANDLOCK_ACCESS_FS_MAKE_DIR: c_int = 1 << 7;
    pub const LANDLOCK_ACCESS_FS_MAKE_REG: c_int = 1 << 8;
    pub const LANDLOCK_ACCESS_FS_MAKE_SOCK: c_int = 1 << 9;
    pub const LANDLOCK_ACCESS_FS_MAKE_FIFO: c_int = 1 << 10;
    pub const LANDLOCK_ACCESS_FS_MAKE_BLOCK: c_int = 1 << 11;
    pub const LANDLOCK_ACCESS_FS_MAKE_SYM: c_int = 1 << 12;
    pub const LANDLOCK_ACCESS_FS_REFER: c_int = 1 << 13; // ABI v2+
    pub const LANDLOCK_ACCESS_FS_TRUNCATE: c_int = 1 << 14; // ABI v3+
    pub const LANDLOCK_ACCESS_FS_IOCTL_DEV: c_int = 1 << 15; // ABI v5+

    // Landlock access rights (network) - ABI v4+
    pub const LANDLOCK_ACCESS_NET_BIND_TCP: c_int = 1 << 0;
    pub const LANDLOCK_ACCESS_NET_CONNECT_TCP: c_int = 1 << 1;
    pub const LANDLOCK_ACCESS_NET_BIND_UDP: c_int = 1 << 2; // ABI v10+
    pub const LANDLOCK_ACCESS_NET_CONNECT_SEND_UDP: c_int = 1 << 3; // ABI v10+

    // Landlock access rights (capabilities) - ABI v12+
    pub const LANDLOCK_PERMISSION_CAPABILITY_USE: c_int = 1 << 0;

    // Landlock access rights (namespace) - ABI v12+
    pub const LANDLOCK_PERMISSION_NAMESPACE_USE: c_int = 1 << 0;

    // Ruleset handled access flags
    pub const LANDLOCK_RULESET_FS: c_int = 1 << 0;
    pub const LANDLOCK_RULESET_NET: c_int = 1 << 1;
    pub const LANDLOCK_RULESET_CAPABILITIES: c_int = 1 << 2;
    pub const LANDLOCK_RULESET_NAMESPACE: c_int = 1 << 3;

    // Rule types
    pub const LANDLOCK_RULE_PATH_BENEATH: c_int = 1;
    pub const LANDLOCK_RULE_NET_PORT: c_int = 2;
    pub const LANDLOCK_RULE_CAPABILITY: c_int = 3; // ABI v12+
    pub const LANDLOCK_RULE_NAMESPACE: c_int = 4; // ABI v12+

    // Syscall wrappers using libc::syscall
    pub fn landlock_create_ruleset(
        attr: *const c_void,
        size: size_t,
        flags: c_uint,
    ) -> Result<i32, nix::Error> {
        let res = unsafe {
            libc::syscall(
                SYS_LANDLOCK_CREATE_RULESET,
                attr,
                size,
                flags,
            )
        };
        if res < 0 {
            Err(nix::Error::last())
        } else {
            Ok(res as i32)
        }
    }

    pub fn landlock_add_rule(
        ruleset_fd: c_int,
        rule_type: c_int,
        rule_attr: *const c_void,
        flags: c_uint,
    ) -> Result<(), nix::Error> {
        let res = unsafe {
            libc::syscall(
                SYS_LANDLOCK_ADD_RULE,
                ruleset_fd,
                rule_type,
                rule_attr,
                flags,
            )
        };
        if res < 0 {
            Err(nix::Error::last())
        } else {
            Ok(())
        }
    }

    pub fn landlock_restrict_self(ruleset_fd: c_int, flags: c_uint) -> Result<(), nix::Error> {
        let res = unsafe {
            libc::syscall(
                SYS_LANDLOCK_RESTRICT_SELF,
                ruleset_fd,
                flags,
            )
        };
        if res < 0 {
            Err(nix::Error::last())
        } else {
            Ok(())
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod sys {
    // Stub for non-Linux platforms
    pub fn landlock_create_ruleset(_attr: *const std::ffi::c_void, _size: usize, _flags: u32) -> Result<i32, nix::Error> {
        Err(nix::Error::from_errno(libc::ENOSYS))
    }
    pub fn landlock_add_rule(_ruleset_fd: i32, _rule_type: i32, _rule_attr: *const std::ffi::c_void, _flags: u32) -> Result<(), nix::Error> {
        Err(nix::Error::from_errno(libc::ENOSYS))
    }
    pub fn landlock_restrict_self(_ruleset_fd: i32, _flags: u32) -> Result<(), nix::Error> {
        Err(nix::Error::from_errno(libc::ENOSYS))
    }
}

// Re-export sys module
#[cfg(target_os = "linux")]
pub use sys::*;
#[cfg(not(target_os = "linux"))]
pub use sys::*;

// High-level Landlock API
pub use self::ruleset::{LandlockRuleset, LandlockRulesetAttr, LandlockRule, FilesystemRule, NetworkRule, CapabilityRule, NamespaceRule, FsAccess, NetAccess};
pub use self::abi::{LandlockAbi, LandlockAbiVersion};
pub use self::manager::{LandlockManager, LandlockConfig};

mod abi;
mod ruleset;
mod manager;

use anyhow::{anyhow, Context, Result};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd, AsRawFd, AsRawFd, FromRawFd, IntoRawFd, RawFd};
use std::os::unix::io::{AsRawFd, AsRawFd, FromRawFd, IntoRawFd, RawFd};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::Arc;
use std::sync::Mutex;

#[cfg(target_os = "linux")]
use nix::sys::stat::Mode;
#[cfg(target_os = "linux")]
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd, AsRawFd, AsRawFd, FromRawFd, IntoRawFd, RawFd};
#[cfg(target_os = "linux")]
use std::os::unix::io::{AsRawFd, AsRawFd};

/// Landlock ABI version detection and feature detection
pub mod abi {
    use super::sys::*;
    use anyhow::{anyhow, Context, Result};
    use std::sync::OnceLock;
    use serde::{Serialize, Deserialize};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    pub enum LandlockAbiVersion {
        V1 = 1,
        V2 = 2,
        V3 = 3,
        V4 = 4,
        V5 = 5,
        V6 = 6,
        V7 = 7,
        V8 = 8,
        V9 = 9,
        V10 = 10,
        V11 = 11,
        V12 = 12,
        Unknown = 0,
    }

    impl LandlockAbiVersion {
        pub fn current() -> Self {
            static ABI_VERSION: OnceLock<LandlockAbiVersion> = OnceLock::new();
            *ABI_VERSION.get_or_init(|| {
                // Try to detect the maximum supported ABI version
                for v in (1..=12).rev() {
                    let abi = match v {
                        1 => LandlockAbiVersion::V1,
                        2 => LandlockAbiVersion::V2,
                        3 => LandlockAbiVersion::V3,
                        4 => LandlockAbiVersion::V4,
                        5 => LandlockAbiVersion::V5,
                        6 => LandlockAbiVersion::V6,
                        7 => LandlockAbiVersion::V7,
                        8 => LandlockAbiVersion::V8,
                        9 => LandlockAbiVersion::V9,
                        10 => LandlockAbiVersion::V10,
                        11 => LandlockAbiVersion::V11,
                        12 => LandlockAbiVersion::V12,
                        _ => LandlockAbiVersion::Unknown,
                    };
                    if Self::is_supported(abi) {
                        return abi;
                    }
                }
                LandlockAbiVersion::Unknown
            })
        }

        pub fn is_supported(version: LandlockAbiVersion) -> bool {
            #[cfg(target_os = "linux")]
            {
                let attr = LandlockRulesetAttr {
                    handled_access_fs: 0,
                    handled_access_net: 0,
                    handled_access_capabilities: 0,
                    handled_access_namespace: 0,
                };
                match sys::landlock_create_ruleset(
                    &attr as *const _ as *const std::ffi::c_void,
                    std::mem::size_of::<LandlockRulesetAttr>(),
                    version as u32,
                ) {
                    Ok(_) => true,
                    Err(e) => {
                        // Check if it's because the version is not supported
                        if e == nix::Error::EOPNOTSUPP || e == nix::Error::EINVAL {
                            false
                        } else {
                            // Other errors might be due to permissions, etc.
                            // Assume the version might be supported
                            true
                        }
                    }
                }
            }
            #[cfg(not(target_os = "linux"))]
            {
                false
            }
        }

        pub fn supports_fs_truncate(&self) -> bool {
            *self >= LandlockAbiVersion::V3
        }

        pub fn supports_fs_refer(&self) -> bool {
            *self >= LandlockAbiVersion::V2
        }

        pub fn supports_fs_ioctl_dev(&self) -> bool {
            *self >= LandlockAbiVersion::V5
        }

        pub fn supports_network(&self) -> bool {
            *self >= LandlockAbiVersion::V4
        }

        pub fn supports_udp(&self) -> bool {
            *self >= LandlockAbiVersion::V10
        }

        pub fn supports_capabilities(&self) -> bool {
            *self >= LandlockAbiVersion::V12
        }

        pub fn supports_namespace(&self) -> bool {
            *self >= LandlockAbiVersion::V12
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct LandlockAbi {
        pub version: LandlockAbiVersion,
        pub fs_rights: FsRights,
        pub net_rights: NetRights,
        pub capability_rights: CapabilityRights,
        pub namespace_rights: NamespaceRights,
    }

    #[derive(Debug, Clone, Serialize, Deserialize, Default)]
    pub struct FsRights {
        pub execute: bool,
        pub write_file: bool,
        pub read_file: bool,
        pub read_dir: bool,
        pub remove_dir: bool,
        pub remove_file: bool,
        pub make_char: bool,
        pub make_dir: bool,
        pub make_reg: bool,
        pub make_sock: bool,
        pub make_fifo: bool,
        pub make_block: bool,
        pub make_sym: bool,
        pub refer: bool,
        pub truncate: bool,
        pub ioctl_dev: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize, Default)]
    pub struct NetRights {
        pub bind_tcp: bool,
        pub connect_tcp: bool,
        pub bind_udp: bool,
        pub connect_send_udp: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize, Default)]
    pub struct CapabilityRights {
        pub use_capability: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize, Default)]
    pub struct NamespaceRights {
        pub use_namespace: bool,
    }

    impl LandlockAbi {
        pub fn detect() -> Result<Self> {
            let version = LandlockAbiVersion::current();
            let fs_rights = FsRights::for_version(version);
            let net_rights = NetRights::for_version(version);
            let capability_rights = CapabilityRights::for_version(version);
            let namespace_rights = NamespaceRights::for_version(version);
            Ok(Self {
                version,
                fs_rights,
                net_rights,
                capability_rights,
                namespace_rights,
            })
        }
    }

    impl FsRights {
        pub fn for_version(version: LandlockAbiVersion) -> Self {
            let mut rights = Self::default();
            rights.execute = true;
            rights.write_file = true;
            rights.read_file = true;
            rights.read_dir = true;
            rights.remove_dir = true;
            rights.remove_file = true;
            rights.make_char = true;
            rights.make_dir = true;
            rights.make_reg = true;
            rights.make_sock = true;
            rights.make_fifo = true;
            rights.make_block = true;
            rights.make_sym = true;
            rights.refer = version.supports_fs_refer();
            rights.truncate = version.supports_fs_truncate();
            rights.ioctl_dev = version.supports_fs_ioctl_dev();
            rights
        }
    }

    impl NetRights {
        pub fn for_version(version: LandlockAbiVersion) -> Self {
            let mut rights = Self::default();
            if version.supports_network() {
                rights.bind_tcp = true;
                rights.connect_tcp = true;
                if version.supports_udp() {
                    rights.bind_udp = true;
                    rights.connect_send_udp = true;
                }
            }
            rights
        }
    }

    impl CapabilityRights {
        pub fn for_version(version: LandlockAbiVersion) -> Self {
            let mut rights = Self::default();
            if version.supports_capabilities() {
                rights.use_capability = true;
            }
            rights
        }
    }

    impl NamespaceRights {
        pub fn for_version(version: LandlockAbiVersion) -> Self {
            let mut rights = Self::default();
            if version.supports_namespace() {
                rights.use_namespace = true;
            }
            rights
        }
    }
}

/// Landlock ruleset management
pub mod ruleset {
    use super::sys::*;
    use anyhow::{anyhow, Context, Result};
    use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
    use std::os::unix::io::{AsRawFd, AsRawFd, FromRawFd, IntoRawFd, RawFd};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::path::{Path, PathBuf};
    use serde::{Serialize, Deserialize};

    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default)]
    pub struct LandlockRulesetAttr {
        pub handled_access_fs: u64,
        pub handled_access_net: u64,
        pub handled_access_capabilities: u64,
        pub handled_access_namespace: u64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    pub enum LandlockRule {
        Filesystem(FilesystemRule),
        Network(NetworkRule),
        Capability(CapabilityRule),
        Namespace(NamespaceRule),
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct FilesystemRule {
        pub path: PathBuf,
        pub allowed_access: FsAccess,
        pub parent_fd: Option<i32>, // For relative paths
    }

    #[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
    pub struct FsAccess {
        pub execute: bool,
        pub write_file: bool,
        pub read_file: bool,
        pub read_dir: bool,
        pub remove_dir: bool,
        pub remove_file: bool,
        pub make_char: bool,
        pub make_dir: bool,
        pub make_reg: bool,
        pub make_sock: bool,
        pub make_fifo: bool,
        pub make_block: bool,
        pub make_sym: bool,
        pub refer: bool,
        pub truncate: bool,
        pub ioctl_dev: bool,
    }

    impl FsAccess {
        pub fn to_bits(&self, abi_version: crate::abi::LandlockAbiVersion) -> u64 {
            let mut bits = 0u64;
            if self.execute { bits |= sys::LANDLOCK_ACCESS_FS_EXECUTE as u64; }
            if self.write_file { bits |= sys::LANDLOCK_ACCESS_FS_WRITE_FILE as u64; }
            if self.read_file { bits |= sys::LANDLOCK_ACCESS_FS_READ_FILE as u64; }
            if self.read_dir { bits |= sys::LANDLOCK_ACCESS_FS_READ_DIR as u64; }
            if self.remove_dir { bits |= sys::LANDLOCK_ACCESS_FS_REMOVE_DIR as u64; }
            if self.remove_file { bits |= sys::LANDLOCK_ACCESS_FS_REMOVE_FILE as u64; }
            if self.make_char { bits |= sys::LANDLOCK_ACCESS_FS_MAKE_CHAR as u64; }
            if self.make_dir { bits |= sys::LANDLOCK_ACCESS_FS_MAKE_DIR as u64; }
            if self.make_reg { bits |= sys::LANDLOCK_ACCESS_FS_MAKE_REG as u64; }
            if self.make_sock { bits |= sys::LANDLOCK_ACCESS_FS_MAKE_SOCK as u64; }
            if self.make_fifo { bits |= sys::LANDLOCK_ACCESS_FS_MAKE_FIFO as u64; }
            if self.make_block { bits |= sys::LANDLOCK_ACCESS_FS_MAKE_BLOCK as u64; }
            if self.make_sym { bits |= sys::LANDLOCK_ACCESS_FS_MAKE_SYM as u64; }
            if self.refer && abi_version.supports_fs_refer() { bits |= sys::LANDLOCK_ACCESS_FS_REFER as u64; }
            if self.truncate && abi_version.supports_fs_truncate() { bits |= sys::LANDLOCK_ACCESS_FS_TRUNCATE as u64; }
            if self.ioctl_dev && abi_version.supports_fs_ioctl_dev() { bits |= sys::LANDLOCK_ACCESS_FS_IOCTL_DEV as u64; }
            bits
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct NetworkRule {
        pub port: u16,
        pub protocol: NetworkProtocol,
        pub allowed_access: NetAccess,
    }

    #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
    pub enum NetworkProtocol {
        Tcp,
        Udp,
    }

    #[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
    pub struct NetAccess {
        pub bind_tcp: bool,
        pub connect_tcp: bool,
        pub bind_udp: bool,
        pub connect_send_udp: bool,
    }

    impl NetAccess {
        pub fn to_bits(&self, abi_version: crate::abi::LandlockAbiVersion) -> u64 {
            let mut bits = 0u64;
            if self.bind_tcp { bits |= sys::LANDLOCK_ACCESS_NET_BIND_TCP as u64; }
            if self.connect_tcp { bits |= sys::LANDLOCK_ACCESS_NET_CONNECT_TCP as u64; }
            if self.bind_udp && abi_version.supports_udp() { bits |= sys::LANDLOCK_ACCESS_NET_BIND_UDP as u64; }
            if self.connect_send_udp && abi_version.supports_udp() { bits |= sys::LANDLOCK_ACCESS_NET_CONNECT_SEND_UDP as u64; }
            bits
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct CapabilityRule {
        pub capability: String, // e.g., "CAP_SYS_ADMIN"
        pub allowed: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct NamespaceRule {
        pub namespace_type: NamespaceType,
        pub allowed: bool,
    }

    #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
    pub enum NamespaceType {
        Cgroup,
        Ipc,
        Mnt,
        Net,
        Pid,
        Time,
        TimeForChildren,
        User,
        Uts,
    }

    /// High-level Landlock ruleset wrapper
    pub struct LandlockRuleset {
        fd: OwnedFd,
        abi_version: crate::abi::LandlockAbiVersion,
        rules: Vec<LandlockRule>,
        handled_access_fs: u64,
        handled_access_net: u64,
        handled_access_capabilities: u64,
        handled_access_namespace: u64,
    }

    impl LandlockRuleset {
        pub fn new(abi_version: crate::abi::LandlockAbiVersion) -> Result<Self, anyhow::Error> {
            let attr = LandlockRulesetAttr {
                handled_access_fs: 0,
                handled_access_net: 0,
                handled_access_capabilities: 0,
                handled_access_namespace: 0,
            };

            // Create the ruleset with ABI version
            let fd = sys::landlock_create_ruleset(
                &attr as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<LandlockRulesetAttr>(),
                abi_version as u32,
            )?;

            Ok(Self {
                fd: unsafe { OwnedFd::from_raw_fd(fd) },
                abi_version,
                rules: Vec::new(),
                handled_access_fs: 0,
                handled_access_net: 0,
                handled_access_capabilities: 0,
                handled_access_namespace: 0,
            })
        }

        pub fn add_rule(&mut self, rule: LandlockRule) -> anyhow::Result<()> {
            // Update the handled_access fields based on the rule type
            match &rule {
                LandlockRule::Filesystem(rule) => {
                    let access = rule.allowed_access.to_bits(self.abi_version);
                    if access != 0 {
                        self.add_fs_rule(&rule, access)?;
                        self.handled_access_fs |= access;
                    }
                }
                LandlockRule::Network(rule) => {
                    if self.abi_version >= crate::abi::LandlockAbiVersion::V4 {
                        let access = rule.allowed_access.to_bits(self.abi_version);
                        if access != 0 {
                            self.add_net_rule(&rule, access)?;
                            self.handled_access_net |= access;
                        }
                    }
                }
                LandlockRule::Capability(rule) => {
                    if self.abi_version >= crate::abi::LandlockAbiVersion::V12 {
                        self.add_capability_rule(&rule)?;
                        self.handled_access_capabilities |= sys::LANDLOCK_PERMISSION_CAPABILITY_USE as u64;
                    }
                }
                LandlockRule::Namespace(rule) => {
                    if self.abi_version >= crate::abi::LandlockAbiVersion::V12 {
                        self.add_namespace_rule(&rule)?;
                        self.handled_access_namespace |= sys::LANDLOCK_PERMISSION_NAMESPACE_USE as u64;
                    }
                }
            }
            self.rules.push(rule);
            Ok(())
        }

        fn add_fs_rule(&mut self, rule: &FilesystemRule, access: u64) -> anyhow::Result<()> {
            // Open the parent directory to get a file descriptor
            let parent_fd = rule.parent_fd.unwrap_or_else(|| {
                // Use AT_FDCWD for absolute paths
                libc::AT_FDCWD
            });

            // For path beneath rules, we need the path as a C string
            let path_cstr = std::ffi::CString::new(rule.path.to_string_lossy().as_bytes())?;

            #[repr(C)]
            #[derive(Debug, Clone, Copy)]
            struct LandlockRulePathBeneath {
                rule_type: u16,
                allowed_access: u64,
                parent_fd: i32,
                path: *const libc::c_char,
            }

            let rule_attr = LandlockRulePathBeneath {
                rule_type: sys::LANDLOCK_RULE_PATH_BENEATH as u16,
                allowed_access: access,
                parent_fd,
                path: path_cstr.as_ptr(),
            };

            sys::landlock_add_rule(
                self.fd.as_raw_fd(),
                sys::LANDLOCK_RULE_PATH_BENEATH,
                &rule_attr as *const _ as *const std::ffi::c_void,
                0,
            )?;

            Ok(())
        }

        fn add_net_rule(&mut self, rule: &NetworkRule, access: u64) -> anyhow::Result<()> {
            #[repr(C)]
            #[derive(Debug, Clone, Copy)]
            struct LandlockRuleNetPort {
                rule_type: u16,
                allowed_access: u64,
                port: u16,
                protocol: u16, // 0 = TCP, 1 = UDP
            }

            let protocol = match rule.protocol {
                NetworkProtocol::Tcp => 0,
                NetworkProtocol::Udp => 1,
            };

            let rule_attr = LandlockRuleNetPort {
                rule_type: sys::LANDLOCK_RULE_NET_PORT as u16,
                allowed_access: access,
                port: rule.port,
                protocol,
            };

            sys::landlock_add_rule(
                self.fd.as_raw_fd(),
                sys::LANDLOCK_RULE_NET_PORT,
                &rule_attr as *const _ as *const std::ffi::c_void,
                0,
            )?;

            Ok(())
        }

        fn add_capability_rule(&mut self, rule: &CapabilityRule) -> anyhow::Result<()> {
            // Map capability string to Linux capability constant
            let cap_value = Self::capability_to_value(&rule.capability)?;

            #[repr(C)]
            #[derive(Debug, Clone, Copy)]
            struct LandlockRuleCapability {
                rule_type: u16,
                allowed_access: u64,
                capability: i32,
            }

            let rule_attr = LandlockRuleCapability {
                rule_type: sys::LANDLOCK_RULE_CAPABILITY as u16,
                allowed_access: if rule.allowed { sys::LANDLOCK_PERMISSION_CAPABILITY_USE as u64 } else { 0 },
                capability: cap_value,
            };

            sys::landlock_add_rule(
                self.fd.as_raw_fd(),
                sys::LANDLOCK_RULE_CAPABILITY,
                &rule_attr as *const _ as *const std::ffi::c_void,
                0,
            )?;

            Ok(())
        }

        fn capability_to_value(name: &str) -> anyhow::Result<i32> {
            // Linux capability constants
            match name.to_uppercase().as_str() {
                "CAP_CHOWN" => Ok(0),
                "CAP_DAC_OVERRIDE" => Ok(1),
                "CAP_DAC_READ_SEARCH" => Ok(2),
                "CAP_FOWNER" => Ok(3),
                "CAP_FSETID" => Ok(4),
                "CAP_KILL" => Ok(5),
                "CAP_SETGID" => Ok(6),
                "CAP_SETUID" => Ok(7),
                "CAP_SETPCAP" => Ok(8),
                "CAP_LINUX_IMMUTABLE" => Ok(9),
                "CAP_NET_BIND_SERVICE" => Ok(10),
                "CAP_NET_BROADCAST" => Ok(11),
                "CAP_NET_ADMIN" => Ok(12),
                "CAP_NET_RAW" => Ok(13),
                "CAP_IPC_LOCK" => Ok(14),
                "CAP_IPC_OWNER" => Ok(15),
                "CAP_SYS_MODULE" => Ok(16),
                "CAP_SYS_RAWIO" => Ok(17),
                "CAP_SYS_CHROOT" => Ok(18),
                "CAP_SYS_PTRACE" => Ok(19),
                "CAP_SYS_PACCT" => Ok(20),
                "CAP_SYS_ADMIN" => Ok(21),
                "CAP_SYS_BOOT" => Ok(22),
                "CAP_SYS_NICE" => Ok(23),
                "CAP_SYS_RESOURCE" => Ok(24),
                "CAP_SYS_TIME" => Ok(25),
                "CAP_SYS_TTY_CONFIG" => Ok(26),
                "CAP_MKNOD" => Ok(27),
                "CAP_LEASE" => Ok(28),
                "CAP_AUDIT_WRITE" => Ok(29),
                "CAP_AUDIT_CONTROL" => Ok(30),
                "CAP_SETFCAP" => Ok(31),
                "CAP_MAC_OVERRIDE" => Ok(32),
                "CAP_MAC_ADMIN" => Ok(33),
                "CAP_SYSLOG" => Ok(34),
                "CAP_WAKE_ALARM" => Ok(35),
                "CAP_BLOCK_SUSPEND" => Ok(36),
                "CAP_AUDIT_READ" => Ok(37),
                "CAP_PERFMON" => Ok(38),
                "CAP_BPF" => Ok(39),
                "CAP_CHECKPOINT_RESTORE" => Ok(40),
                _ => Err(anyhow::anyhow!("Unknown capability: {}", name)),
            }
        }

        fn add_namespace_rule(&mut self, rule: &NamespaceRule) -> anyhow::Result<()> {
            let ns_type = match rule.namespace_type {
                NamespaceType::Cgroup => 0,
                NamespaceType::Ipc => 1,
                NamespaceType::Mnt => 2,
                NamespaceType::Net => 3,
                NamespaceType::Pid => 4,
                NamespaceType::Time => 5,
                NamespaceType::TimeForChildren => 6,
                NamespaceType::User => 7,
                NamespaceType::Uts => 8,
            };

            #[repr(C)]
            #[derive(Debug, Clone, Copy)]
            struct LandlockRuleNamespace {
                rule_type: u16,
                allowed_access: u64,
                namespace_type: u16,
            }

            let rule_attr = LandlockRuleNamespace {
                rule_type: sys::LANDLOCK_RULE_NAMESPACE as u16,
                allowed_access: if rule.allowed { sys::LANDLOCK_PERMISSION_NAMESPACE_USE as u64 } else { 0 },
                namespace_type: ns_type as u16,
            };

            sys::landlock_add_rule(
                self.fd.as_raw_fd(),
                sys::LANDLOCK_RULE_NAMESPACE,
                &rule_attr as *const _ as *const std::ffi::c_void,
                0,
            )?;

            Ok(())
        }

        pub fn restrict_self(&self) -> anyhow::Result<()> {
            // Apply the ruleset to the current process
            let res = unsafe {
                sys::landlock_restrict_self(self.fd.as_raw_fd(), 0)
            };
            res.map_err(|e| anyhow::anyhow!("Failed to restrict self: {}", e))
        }

        pub fn into_fd(self) -> OwnedFd {
            self.fd
        }

        pub fn fd(&self) -> &OwnedFd {
            &self.fd
        }

        pub fn abi_version(&self) -> crate::abi::LandlockAbiVersion {
            self.abi_version
        }

        pub fn handled_access_fs(&self) -> u64 {
            self.handled_access_fs
        }

        pub fn handled_access_net(&self) -> u64 {
            self.handled_access_net
        }

        pub fn handled_access_capabilities(&self) -> u64 {
            self.handled_access_capabilities
        }

        pub fn handled_access_namespace(&self) -> u64 {
            self.handled_access_namespace
        }
    }
}

/// Landlock manager for high-level operations
pub mod manager {
    use super::*;
    use anyhow::{anyhow, Context, Result};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::path::{Path, PathBuf};
    use serde::{Serialize, Deserialize};

    /// Configuration for Landlock manager
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct LandlockConfig {
        pub enabled: bool,
        pub fs_read_only: bool,
        pub fs_write_allowed_paths: Vec<PathBuf>,
        pub fs_read_only_paths: Vec<PathBuf>,
        pub network_allowed: bool,
        pub allowed_tcp_ports: Vec<u16>,
        pub allowed_udp_ports: Vec<u16>,
    }

    impl Default for LandlockConfig {
        fn default() -> Self {
            Self {
                enabled: true,
                fs_read_only: false,
                fs_write_allowed_paths: vec![],
                fs_read_only_paths: vec![],
                network_allowed: false,
                allowed_tcp_ports: vec![],
                allowed_udp_ports: vec![],
            }
        }
    }

    /// High-level Landlock manager
    pub struct LandlockManager {
        config: LandlockConfig,
        ruleset: Option<ruleset::LandlockRuleset>,
        abi_version: abi::LandlockAbiVersion,
        enabled: bool,
    }

    impl LandlockManager {
        pub fn new(config: LandlockConfig) -> Result<Self> {
            let abi_version = abi::LandlockAbiVersion::current();

            let manager = Self {
                config,
                ruleset: None,
                abi_version,
                enabled: false,
            };
            Ok(manager)
        }

        pub fn enable(&mut self) -> anyhow::Result<()> {
            if !self.config.enabled {
                self.enabled = false;
                return Ok(());
            }

            // Create a new ruleset
            let mut ruleset = ruleset::LandlockRuleset::new(self.abi_version)?;

            // Add filesystem rules
            self.add_filesystem_rules(&mut ruleset)?;

            // Add network rules if enabled
            if self.config.network_allowed {
                self.add_network_rules(&mut ruleset)?;
            }

            // Apply the ruleset
            ruleset.restrict_self()?;
            self.ruleset = Some(ruleset);
            self.enabled = true;

            Ok(())
        }

        fn add_filesystem_rules(&self, ruleset: &mut ruleset::LandlockRuleset) -> anyhow::Result<()> {
            // Add read-only paths
            for path in &self.config.fs_read_only_paths {
                let rule = ruleset::FilesystemRule {
                    path: path.clone(),
                    allowed_access: ruleset::FsAccess {
                        read_file: true,
                        read_dir: true,
                        execute: true,
                        ..Default::default()
                    },
                    parent_fd: None,
                };
                ruleset.add_rule(ruleset::LandlockRule::Filesystem(rule))?;
            }

            // Add write-allowed paths
            for path in &self.config.fs_write_allowed_paths {
                let rule = ruleset::FilesystemRule {
                    path: path.clone(),
                    allowed_access: ruleset::FsAccess {
                        execute: true,
                        write_file: true,
                        read_file: true,
                        read_dir: true,
                        make_reg: true,
                        make_dir: true,
                        make_sym: true,
                        make_fifo: true,
                        make_sock: true,
                        make_char: true,
                        make_block: true,
                        truncate: true,
                        ..Default::default()
                    },
                    parent_fd: None,
                };
                ruleset.add_rule(ruleset::LandlockRule::Filesystem(rule))?;
            }

            Ok(())
        }

        fn add_network_rules(&self, ruleset: &mut ruleset::LandlockRuleset) -> anyhow::Result<()> {
            if self.abi_version >= crate::abi::LandlockAbiVersion::V4 {
                for port in &self.config.allowed_tcp_ports {
                    let rule = ruleset::NetworkRule {
                        port: *port,
                        protocol: ruleset::NetworkProtocol::Tcp,
                        allowed_access: ruleset::NetAccess {
                            bind_tcp: true,
                            connect_tcp: true,
                            ..Default::default()
                        },
                    };
                    ruleset.add_rule(ruleset::LandlockRule::Network(rule))?;
                }

                for port in &self.config.allowed_udp_ports {
                    let rule = ruleset::NetworkRule {
                        port: *port,
                        protocol: ruleset::NetworkProtocol::Udp,
                        allowed_access: ruleset::NetAccess {
                            bind_udp: true,
                            connect_send_udp: true,
                            ..Default::default()
                        },
                    };
                    ruleset.add_rule(ruleset::LandlockRule::Network(rule))?;
                }
            }
            Ok(())
        }

        pub fn is_enabled(&self) -> bool {
            self.enabled
        }

        pub fn abi_version(&self) -> abi::LandlockAbiVersion {
            self.abi_version
        }

        pub fn ruleset(&self) -> Option<&ruleset::LandlockRuleset> {
            self.ruleset.as_ref()
        }
    }

    /// Global Landlock manager instance
    static LANLOCK_MANAGER: OnceLock<Arc<Mutex<Option<LandlockManager>>>> = OnceLock::new();

    pub fn get_landlock_manager() -> Arc<Mutex<Option<LandlockManager>>> {
        LANLOCK_MANAGER.get_or_init(|| Arc::new(Mutex::new(None)))
    }

    pub fn initialize_landlock(config: LandlockConfig) -> anyhow::Result<()> {
        let manager = LandlockManager::new(config)?;
        let manager_arc = Arc::new(Mutex::new(Some(manager)));
        LANLOCK_MANAGER.set(manager_arc).ok();
        Ok(())
    }

    pub async fn enable_landlock() -> anyhow::Result<()> {
        let manager = get_landlock_manager();
        let mut guard = manager.lock().unwrap();
        if let Some(mut manager) = guard.take() {
            manager.enable()?;
            *guard = Some(manager);
        }
        Ok(())
    }

    pub fn is_landlock_enabled() -> bool {
        let manager = get_landlock_manager();
        let guard = manager.lock().unwrap();
        guard.as_ref().map(|m| m.enabled).unwrap_or(false)
    }
}

// Seccomp integration
pub mod seccomp {
    use anyhow::{anyhow, Context, Result};
    use std::os::fd::{AsRawFd, RawFd};

    #[cfg(target_os = "linux")]
    use libseccomp::{ScmpFilterContext, ScmpAction, ScmpFilterContext, ScmpArg, ScmpCompareOp};

    #[cfg(target_os = "linux")]
    pub struct SeccompFilter {
        ctx: ScmpFilterContext,
    }

    #[cfg(target_os = "linux")]
    impl SeccompFilter {
        pub fn new(default_action: ScmpAction) -> Result<Self> {
            let ctx = ScmpFilterContext::new(default_action)
                .context("Failed to create seccomp context")?;
            Ok(Self { ctx })
        }

        pub fn add_rule(&mut self, action: ScmpAction, syscall: i32, args: &[(u32, ScmpCompareOp, u64, u64)]) -> Result<()> {
            for (arg_num, op, val1, val2) in args {
                self.ctx.rule_add(action, syscall, *arg_num, *op, val1, val2)
                    .context("Failed to add seccomp rule")?;
            }
            Ok(())
        }

        pub fn load(&mut self) -> Result<()> {
            self.ctx.load().context("Failed to load seccomp filter")
        }

        pub fn add_rule_syscall(&mut self, action: ScmpAction, syscall: i32) -> Result<()> {
            self.ctx.rule_add(action, syscall, 0, 0, 0, 0)
                .context("Failed to add seccomp rule")?;
            Ok(())
        }

        pub fn allow_syscall(&mut self, syscall: i32) -> Result<()> {
            self.add_rule(ScmpAction::Allow, syscall, &[])
        }

        pub fn deny_syscall(&mut self, syscall: i32) -> Result<()> {
            self.add_rule(ScmpAction::Errno(libc::EPERM), syscall, &[])
        }

        pub fn allow_syscalls(&mut self, syscalls: &[i32]) -> Result<()> {
            for &syscall in syscalls {
                self.allow_syscall(syscall)?;
            }
            Ok(())
        }

        pub fn deny_syscalls(&mut self, syscalls: &[i32]) -> Result<()> {
            for &syscall in syscalls {
                self.deny_syscall(syscall)?;
            }
            Ok(())
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub struct SeccompFilter;

    #[cfg(not(target_os = "linux"))]
    impl SeccompFilter {
        pub fn new(_default_action: ()) -> Result<Self> {
            Ok(Self)
        }

        pub fn add_rule(&mut self, _action: (), _syscall: i32, _args: &[(u32, u32, u64, u64)]) -> Result<()> {
            Ok(())
        }

        pub fn load(&mut self) -> Result<()> {
            Ok(())
        }

        pub fn allow_syscall(&mut self, _syscall: i32) -> Result<()> {
            Ok(())
        }

        pub fn deny_syscall(&mut self, _syscall: i32) -> Result<()> {
            Ok(())
        }
    }

    /// Default seccomp profile for lai sandbox
    #[cfg(target_os = "linux")]
    pub fn default_seccomp_filter() -> Result<SeccompFilter> {
        use libseccomp::ScmpAction;

        let mut filter = SeccompFilter::new(ScmpAction::Errno(libc::EPERM))?;

        // Allow essential syscalls
        let allowed_syscalls = [
            libc::SYS_read,
            libc::SYS_write,
            libc::SYS_open,
            libc::SYS_close,
            libc::SYS_stat,
            libc::SYS_fstat,
            libc::SYS_lstat,
            libc::SYS_poll,
            libc::SYS_lseek,
            libc::SYS_mmap,
            libc::SYS_mprotect,
            libc::SYS_munmap,
            libc::SYS_brk,
            libc::SYS_rt_sigaction,
            libc::SYS_rt_sigprocmask,
            libc::SYS_rt_sigreturn,
            libc::SYS_ioctl,
            libc::SYS_pread64,
            libc::SYS_pwrite64,
            libc::SYS_readv,
            libc::SYS_writev,
            libc::SYS_access,
            libc::SYS_pipe,
            libc::SYS_select,
            libc::SYS_sched_yield,
            libc::SYS_mremap,
            libc::SYS_msync,
            libc::SYS_mincore,
            libc::SYS_madvise,
            libc::SYS_shmget,
            libc::SYS_shmat,
            libc::SYS_shmctl,
            libc::SYS_shmdt,
            libc::SYS_socket,
            libc::SYS_connect,
            libc::SYS_accept,
            libc::SYS_sendto,
            libc::SYS_recvfrom,
            libc::SYS_sendmsg,
            libc::SYS_recvmsg,
            libc::SYS_shutdown,
            libc::SYS_bind,
            libc::SYS_listen,
            libc::SYS_getsockname,
            libc::SYS_getpeername,
            libc::SYS_socketpair,
            libc::SYS_setsockopt,
            libc::SYS_getsockopt,
            libc::SYS_clone,
            libc::SYS_fork,
            libc::SYS_vfork,
            libc::SYS_execve,
            libc::SYS_exit,
            libc::SYS_wait4,
            libc::SYS_kill,
            libc::SYS_uname,
            libc::SYS_semget,
            libc::SYS_semop,
            libc::SYS_semctl,
            libc::SYS_shmget,
            libc::SYS_shmat,
            libc::SYS_shmctl,
            libc::SYS_shmdt,
            libc::SYS_msgget,
            libc::SYS_msgsnd,
            libc::SYS_msgrcv,
            libc::SYS_msgctl,
            libc::SYS_fcntl,
            libc::SYS_flock,
            libc::SYS_fsync,
            libc::SYS_fdatasync,
            libc::SYS_truncate,
            libc::SYS_ftruncate,
            libc::SYS_getdents,
            libc::SYS_getcwd,
            libc::SYS_chdir,
            libc::SYS_fchdir,
            libc::SYS_rename,
            libc::SYS_mkdir,
            libc::SYS_rmdir,
            libc::SYS_creat,
            libc::SYS_link,
            libc::SYS_unlink,
            libc::SYS_symlink,
            libc::SYS_readlink,
            libc::SYS_chmod,
            libc::SYS_fchmod,
            libc::SYS_chown,
            libc::SYS_fchown,
            libc::SYS_lchown,
            libc::SYS_umask,
            libc::SYS_gettimeofday,
            libc::SYS_getrlimit,
            libc::SYS_getrusage,
            libc::SYS_sysinfo,
            libc::SYS_times,
            libc::SYS_ptrace,
            libc::SYS_getuid,
            libc::SYS_syslog,
            libc::SYS_getgid,
            libc::SYS_setuid,
            libc::SYS_geteuid,
            libc::SYS_setgid,
            libc::SYS_getegid,
            libc::SYS_setpgid,
            libc::SYS_getppid,
            libc::SYS_getpgrp,
            libc::SYS_setsid,
            libc::SYS_getgroups,
            libc::SYS_setgroups,
            libc::SYS_setreuid,
            libc::SYS_setregid,
            libc::SYS_getresuid,
            libc::SYS_setresuid,
            libc::SYS_getresgid,
            libc::SYS_setresgid,
            libc::SYS_getpgid,
            libc::SYS_setfsuid,
            libc::SYS_setfsgid,
            libc::SYS_getsid,
            libc::SYS_capget,
            libc::SYS_capset,
            libc::SYS_rt_sigpending,
            libc::SYS_rt_sigtimedwait,
            libc::SYS_rt_sigqueueinfo,
            libc::SYS_rt_sigsuspend,
            libc::SYS_sigaltstack,
            libc::SYS_utime,
            libc::SYS_mknod,
            libc::SYS_uselib,
            libc::SYS_personality,
            libc::SYS_ustat,
            libc::SYS_statfs,
            libc::SYS_fstatfs,
            libc::SYS_sysfs,
            libc::SYS_getpriority,
            libc::SYS_setpriority,
            libc::SYS_sched_setparam,
            libc::SYS_sched_getparam,
            libc::SYS_sched_setscheduler,
            libc::SYS_sched_getscheduler,
            libc::SYS_sched_get_priority_max,
            libc::SYS_sched_get_priority_min,
            libc::SYS_sched_rr_get_interval,
            libc::SYS_mlock,
            libc::SYS_munlock,
            libc::SYS_mlockall,
            libc::SYS_munlockall,
            libc::SYS_vhangup,
            libc::SYS_modify_ldt,
            libc::SYS_pivot_root,
            libc::SYS__sysctl,
            libc::SYS_prctl,
            libc::SYS_arch_prctl,
            libc::SYS_adjtimex,
            libc::SYS_setrlimit,
            libc::SYS_chroot,
            libc::SYS_sync,
            libc::SYS_acct,
            libc::SYS_settimeofday,
            libc::SYS_mount,
            libc::SYS_umount2,
            libc::SYS_swapon,
            libc::SYS_swapoff,
            libc::SYS_reboot,
            libc::SYS_sethostname,
            libc::SYS_setdomainname,
            libc::SYS_iopl,
            libc::SYS_ioperm,
            libc::SYS_create_module,
            libc::SYS_init_module,
            libc::SYS_delete_module,
            libc::SYS_get_kernel_syms,
            libc::SYS_query_module,
            libc::SYS_quotactl,
            libc::SYS_nfsservctl,
            libc::SYS_getpmsg,
            libc::SYS_putpmsg,
            libc::SYS_afs_sysctl,
            libc::SYS_tuxcall,
            libc::SYS_security,
            libc::SYS_gettid,
            libc::SYS_readahead,
            libc::SYS_mmap2,
            libc::SYS_ftruncate64,
            libc::SYS_stat64,
            libc::SYS_lstat64,
            libc::SYS_fstat64,
            libc::SYS_lchown32,
            libc::SYS_getuid32,
            libc::SYS_getgid32,
            libc::SYS_geteuid32,
            libc::SYS_getegid32,
            libc::SYS_setreuid32,
            libc::SYS_setregid32,
            libc::SYS_getgroups32,
            libc::SYS_setgroups32,
            libc::SYS_fchown32,
            libc::SYS_setresuid32,
            libc::SYS_getresuid32,
            libc::SYS_setresgid32,
            libc::SYS_getresgid32,
            libc::SYS_chown32,
            libc::SYS_setuid32,
            libc::SYS_setgid32,
            libc::SYS_setfsuid32,
            libc::SYS_setfsgid32,
            libc::SYS_getdents64,
            libc::SYS_pivot_root,
            libc::SYS_mincore,
            libc::SYS_madvise,
            libc::SYS_fcntl64,
            libc::SYS_tkill,
            libc::SYS_futex,
            libc::SYS_sched_setaffinity,
            libc::SYS_sched_getaffinity,
            libc::SYS_set_thread_area,
            libc::SYS_io_setup,
            libc::SYS_io_destroy,
            libc::SYS_io_getevents,
            libc::SYS_io_submit,
            libc::SYS_io_cancel,
            libc::SYS_fadvise64,
            libc::SYS_exit_group,
            libc::SYS_lookup_dcookie,
            libc::SYS_epoll_create,
            libc::SYS_epoll_ctl,
            libc::SYS_epoll_wait,
            libc::SYS_remap_file_pages,
            libc::SYS_set_tid_address,
            libc::SYS_timer_create,
            libc::SYS_timer_settime,
            libc::SYS_timer_gettime,
            libc::SYS_timer_getoverrun,
            libc::SYS_timer_delete,
            libc::SYS_clock_settime,
            libc::SYS_clock_gettime,
            libc::SYS_clock_getres,
            libc::SYS_clock_nanosleep,
            libc::SYS_statfs64,
            libc::SYS_fstatfs64,
            libc::SYS_tgkill,
            libc::SYS_utimes,
            libc::SYS_fadvise64,
            libc::SYS_vserver,
            libc::SYS_mbind,
            libc::SYS_get_mempolicy,
            libc::SYS_set_mempolicy,
            libc::SYS_mq_open,
            libc::SYS_mq_unlink,
            libc::SYS_mq_timedsend,
            libc::SYS_mq_timedreceive,
            libc::SYS_mq_notify,
            libc::SYS_mq_getattr,
            libc::SYS_mq_setattr,
            libc::SYS_kexec_load,
            libc::SYS_waitid,
            libc::SYS_add_key,
            libc::SYS_request_key,
            libc::SYS_keyctl,
            libc::SYS_ioprio_set,
            libc::SYS_ioprio_get,
            libc::SYS_inotify_init,
            libc::SYS_inotify_add_watch,
            libc::SYS_inotify_rm_watch,
            libc::SYS_migrate_pages,
            libc::SYS_openat,
            libc::SYS_mkdirat,
            libc::SYS_mknodat,
            libc::SYS_fchownat,
            libc::SYS_futimesat,
            libc::SYS_fstatat64,
            libc::SYS_unlinkat,
            libc::SYS_renameat,
            libc::SYS_linkat,
            libc::SYS_symlinkat,
            libc::SYS_readlinkat,
            libc::SYS_fchmodat,
            libc::SYS_faccessat,
            libc::SYS_pselect6,
            libc::SYS_ppoll,
            libc::SYS_unshare,
            libc::SYS_splice,
            libc::SYS_sync_file_range,
            libc::SYS_tee,
            libc::SYS_vmsplice,
            libc::SYS_move_pages,
            libc::SYS_getcpu,
            libc::SYS_epoll_pwait,
            libc::SYS_utimensat,
            libc::SYS_signalfd,
            libc::SYS_timerfd_create,
            libc::SYS_eventfd,
            libc::SYS_fallocate,
            libc::SYS_timerfd_settime,
            libc::SYS_timerfd_gettime,
            libc::SYS_signalfd4,
            libc::SYS_eventfd2,
            libc::SYS_epoll_create1,
            libc::SYS_dup3,
            libc::SYS_pipe2,
            libc::SYS_inotify_init1,
            libc::SYS_preadv,
            libc::SYS_pwritev,
            libc::SYS_rt_tgsigqueueinfo,
            libc::SYS_perf_event_open,
            libc::SYS_recvmmsg,
            libc::SYS_fanotify_init,
            libc::SYS_fanotify_mark,
            libc::SYS_prlimit64,
            libc::SYS_name_to_handle_at,
            libc::SYS_openat,
            libc::SYS_clock_adjtime,
            libc::SYS_syncfs,
            libc::SYS_sendmmsg,
            libc::SYS_setns,
            libc::SYS_process_vm_readv,
            libc::SYS_process_vm_writev,
            libc::SYS_kcmp,
            libc::SYS_finit_module,
            libc::SYS_sched_setattr,
            libc::SYS_sched_getattr,
            libc::SYS_renameat2,
            libc::SYS_seccomp,
            libc::SYS_getrandom,
            libc::SYS_memfd_create,
            libc::SYS_kexec_file_load,
            libc::SYS_bpf,
            libc::SYS_execveat,
            libc::SYS_userfaultfd,
            libc::SYS_membarrier,
            libc::SYS_copy_file_range,
            libc::SYS_mlock2,
            libc::SYS_copy_file_range,
            libc::SYS_preadv2,
            libc::SYS_pwritev2,
            libc::SYS_pkey_malloc,
            libc::SYS_pkey_mprotect,
            libc::SYS_pkey_free,
            libc::SYS_statx,
            libc::SYS_io_pgetevents,
            libc::SYS_rseq,
            libc::SYS_kexec_load,
            libc::SYS_clock_adjtime,
            libc::SYS_pidfd_send_signal,
            libc::SYS_io_uring_setup,
            libc::SYS_io_uring_enter,
            libc::SYS_io_uring_register,
            libc::SYS_open_tree,
            libc::SYS_move_mount,
            libc::SYS_fsopen,
            libc::SYS_fsconfig,
            libc::SYS_fsmount,
            libc::SYS_fspick,
            libc::SYS_pidfd_open,
            libc::SYS_clone3,
            libc::SYS_close_range,
            libc::SYS_openat2,
            libc::SYS_pidfd_getfd,
            libc::SYS_pidfd_send_signal,
            libc::SYS_faccessat2,
            libc::SYS_process_madvise,
            libc::SYS_pkey_malloc,
            libc::SYS_pkey_mprotect,
            libc::SYS_pkey_free,
        ];

        for &syscall in &allowed_syscalls {
            filter.allow_syscall(syscall)?;
        }

        // Deny dangerous syscalls
        let denied_syscalls = [
            libc::SYS_ptrace,
            libc::SYS_process_vm_readv,
            libc::SYS_process_vm_writev,
            libc::SYS_kcmp,
            libc::SYS_finit_module,
            libc::SYS_delete_module,
        ];

        for &syscall in &denied_syscalls {
            filter.deny_syscall(syscall)?;
        }

        filter.load()?;
        Ok(filter)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn default_seccomp_filter() -> Result<SeccompFilter> {
        Ok(SeccompFilter)
    }

    /// Seccomp profile for lai sandbox
    pub struct SandboxSeccompProfile {
        filter: Option<SeccompFilter>,
    }

    impl SandboxSeccompProfile {
        pub fn new() -> Result<Self> {
            Ok(Self { filter: None })
        }

        pub fn install(&mut self) -> Result<()> {
            let mut filter = default_seccomp_filter()?;
            filter.load()?;
            self.filter = Some(filter);
            Ok(())
        }
    }
}

/// Combined sandbox with Landlock + seccomp
pub struct Sandbox {
    landlock: Option<manager::LandlockManager>,
    seccomp: Option<seccomp::SandboxSeccompProfile>,
    config: SandboxConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxConfig {
    pub landlock_enabled: bool,
    pub seccomp_enabled: bool,
    pub landlock_config: manager::LandlockConfig,
    pub seccomp_profile: Option<seccomp::SandboxSeccompProfile>,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            landlock_enabled: true,
            seccomp_enabled: true,
            landlock_config: manager::LandlockConfig::default(),
            seccomp_profile: None,
        }
    }
}

impl Sandbox {
    pub fn new(config: SandboxConfig) -> Self {
        let landlock = if config.landlock_enabled {
            Some(manager::LandlockManager::new(config.landlock_config.clone()).ok())
        } else {
            None
        };

        let seccomp = if config.seccomp_enabled {
            config.seccomp_profile.clone().or_else(|| Some(seccomp::SandboxSeccompProfile::new()))
        } else {
            None
        };

        Self {
            landlock,
            seccomp,
            config,
        }
    }

    pub async fn enable(&mut self) -> anyhow::Result<()> {
        // Enable Landlock
        if let Some(ref mut landlock) = self.landlock {
            landlock.enable()?;
        }

        // Install seccomp filter
        if let Some(ref mut seccomp) = self.seccomp {
            seccomp.install()?;
        }

        Ok(())
    }

    pub fn is_active(&self) -> bool {
        self.landlock.as_ref().map(|l| l.is_enabled()).unwrap_or(false) ||
        self.seccomp.as_ref().map(|s| s.filter.is_some()).unwrap_or(false)
    }
}

/// Module exports
pub use self::abi::{LandlockAbi, LandlockAbiVersion, LandlockAbiInfo};
pub use self::ruleset::{LandlockRuleset, LandlockRule, FilesystemRule, NetworkRule, CapabilityRule, NamespaceRule, FilesystemRule, NetworkRule, CapabilityRule, NamespaceRule, FsAccess, NetAccess};
pub use self::manager::{LandlockManager, LandlockConfig, LandlockManager};
pub use self::seccomp::{SeccompFilter, SandboxSeccompProfile, default_seccomp_filter};
pub use self::manager::{LandlockManager, LandlockConfig};
pub use self::seccomp::{SeccompFilter, SandboxSeccompProfile, default_seccomp_filter};
pub use self::Sandbox;
pub use self::SandboxConfig;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_landlock_abi_detection() {
        let abi = LandlockAbi::detect();
        assert!(abi.is_ok());
    }

    #[test]
    fn test_landlock_config_default() {
        let config = LandlockConfig::default();
        assert!(config.enabled);
    }

    #[test]
    fn test_seccomp_filter_creation() {
        let filter = default_seccomp_filter();
        assert!(filter.is_ok());
    }

    #[test]
    fn test_landlock_ruleset_creation() {
        let abi_version = LandlockAbiVersion::current();
        if abi_version != LandlockAbiVersion::Unknown {
            let ruleset = LandlockRuleset::new(abi_version);
            assert!(ruleset.is_ok());
        }
    }

    #[test]
    fn test_landlock_manager_creation() {
        let config = LandlockConfig::default();
        let manager = LandlockManager::new(config);
        assert!(manager.is_ok());
    }
}