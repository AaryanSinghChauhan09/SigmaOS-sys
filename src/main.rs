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

fn parse_caps(s: &str) -> Vec<Capability> {
    s.split(',')
        .filter_map(|c| match c.trim().to_ascii_lowercase().as_str() {
            "sysadmin" => Some(Capability::SysAdmin),
            "netadmin" => Some(Capability::NetAdmin),
            "sysptrace" => Some(Capability::SysPtrace),
            "dacoverride" => Some(Capability::DacOverride),
            "setuid" => Some(Capability::SetUid),
            _ => None,
        })
        .collect()
}

type Case = (
    &'static str,
    SyscallArgs,
    Vec<Capability>,
    Result<i64, &'static str>,
);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let table = demo_table();
    match args.first().map(String::as_str) {
        Some("selftest") | None => {
            println!("registered syscalls: {}", table.len());
            let admin = vec![Capability::SysAdmin];
            // (name, args, caps, expected: Ok(v) or Err-substring)
            let cases: Vec<Case> = vec![
                ("getpid", SyscallArgs::new(1), vec![], Ok(4242)),
                (
                    "add(20,22)",
                    SyscallArgs::new(2).with_arg(0, 20).with_arg(1, 22),
                    vec![],
                    Ok(42),
                ),
                (
                    "admin w/o cap",
                    SyscallArgs::new(3),
                    vec![],
                    Err("capability"),
                ),
                ("admin w/ cap", SyscallArgs::new(3), admin.clone(), Ok(0)),
                ("fault", SyscallArgs::new(4), vec![], Ok(-14)),
                (
                    "unknown nr 99",
                    SyscallArgs::new(99),
                    vec![],
                    Err("unknown"),
                ),
            ];
            let mut failures = 0;
            for (name, a, caps, expected) in cases {
                let got = table.dispatch(&a, &caps);
                let ok = match (&got, &expected) {
                    (Ok(v), Ok(e)) => v == e,
                    (Err(e), Err(sub)) => e.to_string().contains(sub),
                    _ => false,
                };
                match &got {
                    Ok(v) => println!("{name}: -> {v}{}", if ok { "" } else { "  UNEXPECTED" }),
                    Err(e) => {
                        println!(
                            "{name}: table-error {e}{}",
                            if ok { "" } else { "  UNEXPECTED" }
                        )
                    }
                }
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
                eprintln!("usage: sys call <nr> [a0 a1 a2] [--caps CAP,CAP]");
                return ExitCode::from(2);
            };
            let Ok(nr) = nr_s.parse::<u64>() else {
                eprintln!("bad nr: {nr_s}");
                return ExitCode::from(2);
            };
            let mut caps = Vec::new();
            let mut arg_vals = Vec::new();
            let mut i = 2;
            while i < args.len() {
                if args[i] == "--caps" {
                    if let Some(c) = args.get(i + 1) {
                        caps = parse_caps(c);
                    }
                    i += 1;
                } else if let Ok(v) = args[i].parse::<u64>() {
                    arg_vals.push(v);
                }
                i += 1;
            }
            let mut a = SyscallArgs::new(nr);
            for (j, v) in arg_vals.iter().enumerate().take(6) {
                a = a.with_arg(j, *v);
            }
            match table.dispatch(&a, &caps) {
                Ok(v) => {
                    println!("{v}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("table error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("unknown command: {}", args[0]);
            ExitCode::from(2)
        }
    }
}
