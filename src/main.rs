//! SigmaOS-sys — syscall-table self-test CLI.
//!
//! Commands:
//!   selftest   register demo syscalls and dispatch calls,
//!              printing results including capability gating
//!              and negative-errno returns
//!   call <nr> [a0 a1 a2] [--caps CAP,CAP]
//!              dispatch against the demo table (args as u64)

use sigmaos_sys::{AbiError, Capability, FnHandler, SyscallArgs, SyscallEntry, SyscallTable};
use std::process::ExitCode;

fn demo_table() -> SyscallTable {
    let mut t = SyscallTable::new();
    // nr 1: getpid-like, returns constant
    t.register(SyscallEntry {
        nr: 1,
        name: "sys_demo_pid",
        required: None,
        handler: Box::new(FnHandler(|_: &SyscallArgs| Ok(4242))),
    })
    .unwrap();
    // nr 2: arg echo — returns arg0 + arg1
    t.register(SyscallEntry {
        nr: 2,
        name: "sys_demo_add",
        required: None,
        handler: Box::new(FnHandler(|a: &SyscallArgs| Ok(a.arg0.wrapping_add(a.arg1)))),
    })
    .unwrap();
    // nr 3: privileged — requires SysAdmin
    t.register(SyscallEntry {
        nr: 3,
        name: "sys_demo_admin",
        required: Some(Capability::SysAdmin),
        handler: Box::new(FnHandler(|_: &SyscallArgs| Ok(0))),
    })
    .unwrap();
    // nr 4: always fails with BadAddress -> -14
    t.register(SyscallEntry {
        nr: 4,
        name: "sys_demo_fault",
        required: None,
        handler: Box::new(FnHandler(|_: &SyscallArgs| Err(AbiError::BadAddress))),
    })
    .unwrap();
    t
}

fn demo_args(nr: u64, values: &[u64]) -> SyscallArgs {
    let mut args = SyscallArgs::new(nr);
    for (index, value) in values.iter().copied().enumerate() {
        args = args
            .with_arg(index, value)
            .expect("demo syscall argument index is within the six-register frame");
    }
    args
}

fn parse_caps(s: &str) -> Result<Vec<Capability>, String> {
    let mut caps = Vec::new();
    for name in s.split(',') {
        let cap = match name.trim().to_ascii_lowercase().as_str() {
            "sysadmin" => Capability::SysAdmin,
            "netadmin" => Capability::NetAdmin,
            "sysptrace" => Capability::SysPtrace,
            "dacoverride" => Capability::DacOverride,
            "setuid" => Capability::SetUid,
            "" => return Err("capability list contains an empty name".into()),
            unknown => return Err(format!("unknown capability: {unknown}")),
        };
        if caps.contains(&cap) {
            return Err(format!("duplicate capability: {}", name.trim()));
        }
        caps.push(cap);
    }
    Ok(caps)
}

type Case = (&'static str, SyscallArgs, Vec<Capability>, i64);

fn is_errno_result(value: i64) -> bool {
    (-4095..0).contains(&value)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let table = demo_table();
    match args.first().map(String::as_str) {
        Some("selftest") | None => {
            println!("registered syscalls: {}", table.len());
            let admin = vec![Capability::SysAdmin];
            // (name, args, caps, expected raw syscall result)
            let cases: Vec<Case> = vec![
                ("getpid", SyscallArgs::new(1), vec![], 4242),
                ("add(20,22)", demo_args(2, &[20, 22]), vec![], 42),
                ("admin w/o cap", SyscallArgs::new(3), vec![], -1),
                ("admin w/ cap", SyscallArgs::new(3), admin.clone(), 0),
                ("fault", SyscallArgs::new(4), vec![], -14),
                ("unknown nr 99", SyscallArgs::new(99), vec![], -38),
            ];
            let mut failures = 0;
            for (name, a, caps, expected) in cases {
                let got = table.dispatch(&a, &caps);
                let ok = got == expected;
                println!("{name}: -> {got}{}", if ok { "" } else { "  UNEXPECTED" });
                if !ok {
                    failures += 1;
                }
            }
            if failures > 0 {
                eprintln!("{failures} check(s) failed");
                ExitCode::FAILURE
            } else {
                println!("selftest OK");
                ExitCode::SUCCESS
            }
        }
        Some("call") => {
            let Some(nr_s) = args.get(1) else {
                eprintln!("usage: sys call <nr> [a0 ... a5] [--caps CAP,CAP]");
                return ExitCode::from(2);
            };
            let Ok(nr) = nr_s.parse::<u64>() else {
                eprintln!("bad nr: {nr_s}");
                return ExitCode::from(2);
            };
            let mut caps = Vec::new();
            let mut caps_seen = false;
            let mut arg_vals = Vec::new();
            let mut i = 2;
            while i < args.len() {
                if args[i] == "--caps" {
                    if caps_seen {
                        eprintln!("--caps may be specified only once");
                        return ExitCode::from(2);
                    }
                    let Some(value) = args.get(i + 1) else {
                        eprintln!("--caps requires a comma-separated capability list");
                        return ExitCode::from(2);
                    };
                    caps = match parse_caps(value) {
                        Ok(parsed) => parsed,
                        Err(error) => {
                            eprintln!("invalid --caps value: {error}");
                            return ExitCode::from(2);
                        }
                    };
                    caps_seen = true;
                    i += 2;
                    continue;
                } else {
                    let value = match args[i].parse::<u64>() {
                        Ok(value) => value,
                        Err(_) => {
                            eprintln!("invalid syscall argument: {}", args[i]);
                            return ExitCode::from(2);
                        }
                    };
                    if arg_vals.len() == 6 {
                        eprintln!("a syscall accepts at most six register arguments");
                        return ExitCode::from(2);
                    }
                    arg_vals.push(value);
                }
                i += 1;
            }
            let mut a = SyscallArgs::new(nr);
            for (j, v) in arg_vals.iter().copied().enumerate() {
                a = match a.with_arg(j, v) {
                    Ok(updated) => updated,
                    Err(error) => {
                        eprintln!("invalid syscall argument: {error}");
                        return ExitCode::from(2);
                    }
                };
            }
            let result = table.dispatch(&a, &caps);
            println!("{result}");
            if is_errno_result(result) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        _ => {
            eprintln!("unknown command: {}", args[0]);
            ExitCode::from(2)
        }
    }
}
