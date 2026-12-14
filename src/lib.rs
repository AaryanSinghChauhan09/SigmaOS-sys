#![forbid(unsafe_code)]

//! SigmaOS-sys — shared syscall/ABI abstraction layer.
//!
//! The single mechanism through which userland reaches kernel services:
//! - [`SyscallHandler`]: trait every kernel subsystem implements
//! - [`SyscallTable`]: number -> handler registry (dispatch, like Linux's
//!   `sys_call_table`)
//! - [`AbiError`]: kernel-side error type mapped to userspace errno
//! - [`Capability`]: least-privilege permission flags checked at dispatch
//!
//! Policy (which capabilities a process holds) is decided above this
//! layer; this crate is pure mechanism — stable ABI, no hidden state.

use std::collections::BTreeMap;
use std::fmt;

/// Kernel-side syscall error; converted to userspace errno at the boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbiError {
    /// Maps to EPERM (1).
    PermissionDenied,
    /// Maps to ENOENT (2).
    NotFound,
    /// Maps to EINVAL (22).
    InvalidArgument,
    /// Maps to ENOSYS (38).
    NotImplemented,
    /// Maps to EAGAIN (11).
    WouldBlock,
    /// Maps to EFAULT (14).
    BadAddress,
    /// Maps to EIO (5).
    Io,
    /// Maps to ENOMEM (12).
    OutOfMemory,
    /// Validated custom errno value for subsystem-specific errors.
    Custom(Errno),
}

/// A positive errno value that fits the syscall ABI's reserved error range.
///
/// Construction is checked so a custom error cannot be mistaken for a
/// successful syscall result or overflow the negative errno representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Errno(i32);

impl Errno {
    /// Largest errno value represented as an error by the syscall ABI.
    pub const MAX: i32 = 4095;

    /// Construct a custom errno in the inclusive range 1..=4095.
    pub fn new(value: i32) -> Result<Self, InvalidErrno> {
        if (1..=Self::MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(InvalidErrno(value))
        }
    }

    pub const fn get(self) -> i32 {
        self.0
    }
}

/// A custom errno outside the syscall ABI's valid error range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidErrno(pub i32);

impl fmt::Display for InvalidErrno {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "errno {} is outside 1..=4095", self.0)
    }
}
impl std::error::Error for InvalidErrno {}

impl AbiError {
    /// POSIX errno number (x86_64 asm-generic values).
    pub fn errno(&self) -> i32 {
        match self {
            AbiError::PermissionDenied => 1,
            AbiError::NotFound => 2,
            AbiError::Io => 5,
            AbiError::WouldBlock => 11,
            AbiError::OutOfMemory => 12,
            AbiError::BadAddress => 14,
            AbiError::InvalidArgument => 22,
            AbiError::NotImplemented => 38,
            AbiError::Custom(n) => n.get(),
        }
    }
}

impl fmt::Display for AbiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "abi error {}", self.errno())
    }
}
impl std::error::Error for AbiError {}

/// Syscall argument block — raw registers, like the kernel entry frame.
#[derive(Debug, Clone, Default)]
pub struct SyscallArgs {
    pub nr: u64,
    pub arg0: u64,
    pub arg1: u64,
    pub arg2: u64,
    pub arg3: u64,
    pub arg4: u64,
    pub arg5: u64,
}

impl SyscallArgs {
    pub fn new(nr: u64) -> Self {
        Self {
            nr,
            ..Default::default()
        }
    }
    pub fn arg(&self, i: usize) -> Option<u64> {
        match i {
            0 => Some(self.arg0),
            1 => Some(self.arg1),
            2 => Some(self.arg2),
            3 => Some(self.arg3),
            4 => Some(self.arg4),
            5 => Some(self.arg5),
            _ => None,
        }
    }
    pub fn with_arg(mut self, i: usize, v: u64) -> Result<Self, ArgumentIndexError> {
        match i {
            0 => self.arg0 = v,
            1 => self.arg1 = v,
            2 => self.arg2 = v,
            3 => self.arg3 = v,
            4 => self.arg4 = v,
            5 => self.arg5 = v,
            _ => return Err(ArgumentIndexError(i)),
        }
        Ok(self)
    }
}

/// Index outside the six registers in a syscall argument frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArgumentIndexError(pub usize);

impl fmt::Display for ArgumentIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "syscall argument index {} is outside 0..6", self.0)
    }
}
impl std::error::Error for ArgumentIndexError {}

/// One syscall implementation — the `sys_*` function analogue.
/// Handlers are pure mechanism: they get raw args and return a raw value
/// or an [`AbiError`] that becomes the userspace errno.
pub type SyscallResult = Result<u64, AbiError>;
pub trait SyscallHandler: Send + Sync {
    fn handle(&self, args: &SyscallArgs) -> SyscallResult;
}

/// Capability flags — least privilege, checked before dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    /// CAP_SYS_ADMIN analogue — mount, module load, etc.
    SysAdmin = 1 << 0,
    /// CAP_NET_ADMIN analogue — interface/route mutation.
    NetAdmin = 1 << 1,
    /// CAP_SYS_PTRACE analogue — process inspection/control.
    SysPtrace = 1 << 2,
    /// CAP_DAC_OVERRIDE analogue — bypass file permission checks.
    DacOverride = 1 << 3,
    /// CAP_SETUID analogue — credential changes.
    SetUid = 1 << 4,
}

/// A registered syscall: number, required capability, handler.
pub struct SyscallEntry {
    pub nr: u64,
    pub name: &'static str,
    pub required: Option<Capability>,
    pub handler: Box<dyn SyscallHandler>,
}

/// Errors from table construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableError {
    DuplicateNumber(u64),
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TableError::DuplicateNumber(n) => write!(f, "duplicate syscall number {n}"),
        }
    }
}
impl std::error::Error for TableError {}

/// `sys_call_table` analogue.
#[derive(Default)]
pub struct SyscallTable {
    entries: BTreeMap<u64, SyscallEntry>,
}

impl SyscallTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, entry: SyscallEntry) -> Result<(), TableError> {
        if self.entries.contains_key(&entry.nr) {
            return Err(TableError::DuplicateNumber(entry.nr));
        }
        self.entries.insert(entry.nr, entry);
        Ok(())
    }

    /// Dispatch a syscall for a caller holding `caps`.
    ///
    /// Returns the raw syscall-ABI result: success values are returned
    /// directly and failures are returned as negative errno values.
    /// Unknown numbers map to ENOSYS; missing capabilities map to EPERM.
    pub fn dispatch(&self, args: &SyscallArgs, caps: &[Capability]) -> i64 {
        let Some(entry) = self.entries.get(&args.nr) else {
            return -(AbiError::NotImplemented.errno() as i64);
        };
        if let Some(need) = entry.required {
            if !caps.contains(&need) {
                return -(AbiError::PermissionDenied.errno() as i64);
            }
        }
        match entry.handler.handle(args) {
            Ok(v) => v as i64,
            Err(e) => -(e.errno() as i64),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn contains(&self, nr: u64) -> bool {
        self.entries.contains_key(&nr)
    }
}

/// Convenience: boxed closure handler.
pub struct FnHandler<F>(pub F);
impl<F> SyscallHandler for FnHandler<F>
where
    F: Fn(&SyscallArgs) -> SyscallResult + Send + Sync,
{
    fn handle(&self, args: &SyscallArgs) -> SyscallResult {
        (self.0)(args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_with_getpid() -> SyscallTable {
        let mut t = SyscallTable::new();
        t.register(SyscallEntry {
            nr: 39, // getpid on x86_64
            name: "getpid",
            required: None,
            handler: Box::new(FnHandler(|_: &SyscallArgs| Ok(4242))),
        })
        .unwrap();
        t
    }

    #[test]
    fn dispatch_returns_handler_value() {
        let t = table_with_getpid();
        let args = SyscallArgs::new(39);
        assert_eq!(t.dispatch(&args, &[]), 4242);
    }

    #[test]
    fn dispatch_raw_returns_negative_errno() {
        let mut t = SyscallTable::new();
        t.register(SyscallEntry {
            nr: 1,
            name: "write",
            required: None,
            handler: Box::new(FnHandler(|_: &SyscallArgs| Err(AbiError::BadAddress))),
        })
        .unwrap();
        let args = SyscallArgs::new(1);
        assert_eq!(t.dispatch(&args, &[]), -14);
    }

    #[test]
    fn unknown_syscall_returns_enosys() {
        let t = SyscallTable::new();
        assert_eq!(t.dispatch(&SyscallArgs::new(9999), &[]), -38);
    }

    #[test]
    fn capability_gate_returns_eperm() {
        let mut t = SyscallTable::new();
        t.register(SyscallEntry {
            nr: 165, // mount
            name: "mount",
            required: Some(Capability::SysAdmin),
            handler: Box::new(FnHandler(|_: &SyscallArgs| Ok(0))),
        })
        .unwrap();
        let args = SyscallArgs::new(165);
        assert_eq!(t.dispatch(&args, &[]), -1);
        assert_eq!(t.dispatch(&args, &[Capability::SysAdmin]), 0);
    }

    #[test]
    fn duplicate_registration_rejected() {
        let mut t = SyscallTable::new();
        let e = || SyscallEntry {
            nr: 1,
            name: "x",
            required: None,
            handler: Box::new(FnHandler(|_: &SyscallArgs| Ok(0))),
        };
        t.register(e()).unwrap();
        assert!(matches!(
            t.register(e()),
            Err(TableError::DuplicateNumber(1))
        ));
    }

    #[test]
    fn args_accessor_roundtrip() {
        let a = SyscallArgs::new(9)
            .with_arg(0, 0x1000)
            .unwrap()
            .with_arg(2, 4096)
            .unwrap();
        assert_eq!(a.arg(0), Some(0x1000));
        assert_eq!(a.arg(2), Some(4096));
        assert_eq!(a.arg(5), Some(0));
        assert_eq!(a.arg(6), None);
    }
}
