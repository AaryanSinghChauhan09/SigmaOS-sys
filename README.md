# SigmaOS-sys

`SigmaOS-sys` is a safe Rust syscall-dispatch mechanism. It provides a
six-register argument frame, a number-to-handler table, capability checks,
and raw negative errno return values. Unknown numbers return `-ENOSYS`; a
missing required capability returns `-EPERM`. Duplicate registrations remain
table-construction errors.

The included `sys` CLI runs a demonstration table. This crate does not install
an architecture syscall-entry handler and is not yet connected to the booted
system's process, memory, filesystem, or network services.

Invalid argument-register indexes return explicit errors; invalid CLI values
and unknown capabilities are rejected instead of silently ignored.
Custom handler errno values use a checked `Errno` type restricted to
`1..=4095`, so they remain within the negative syscall error range. The
capability slice passed to dispatch must be built by trusted kernel policy;
the CLI's `--caps` flag is only a demonstration input and grants no real
system privilege.

## Build

```sh
cargo check
```

## See Also

- `SigmaOS-kernel-linux` — x86-64 syscall ABI metadata and errno mapping.
- `SigmaOS-kernel` — kernel component entry point.
