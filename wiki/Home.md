# SigmaOS syscall dispatch mechanism

## Responsibilities

The crate provides a syscall argument frame, a number-to-handler registry,
capability checks, and the negative-errno return convention. It contains no
architecture entry code and currently has no process, memory, filesystem, or
network service implementations connected to it.

The `sys` executable uses a demonstration table for local inspection; its
handlers do not represent live kernel operations.

## Safe argument access

`SyscallArgs::arg(index)` returns `None` for indexes outside the six-register
frame. `with_arg(index, value)` returns `ArgumentIndexError` for invalid
indexes. Handlers should map missing arguments to `AbiError::InvalidArgument`
instead of supplying a default value.

The CLI rejects malformed numeric arguments, more than six register values,
unknown capability names, repeated capability flags, and duplicate capability
names with a usage error.

Custom handler errors use the checked `Errno` type, limited to `1..=4095`, so
they cannot escape the syscall ABI's negative error range. Dispatch capability
lists must come from trusted kernel policy. The CLI's `--caps` argument only
drives the demonstration table and is not an authorization mechanism.

## Dispatch boundary

`SyscallTable::dispatch` enforces a registered capability requirement before
calling a handler. It maps handler errors to negative errno values, unknown
numbers to `-ENOSYS`, and capability denials to `-EPERM`. Duplicate
registrations are rejected while constructing the table.

This mechanism still needs to be connected to an architecture syscall entry
and concrete kernel services before it can serve user processes.
