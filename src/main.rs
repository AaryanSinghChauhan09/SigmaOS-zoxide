#![forbid(unsafe_code)]

//! sigmaos-zoxide — frecency directory jumper CLI.
//!
//! Usage:
//!   sigmaos-zoxide add <dir>              Record a directory visit
//!   sigmaos-zoxide query <terms...>       Print matching dirs, best first
//!   sigmaos-zoxide list                   List all tracked dirs by rank
//!   sigmaos-zoxide remove <dir>           Forget a tracked directory
//!   sigmaos-zoxide init <bash|zsh|fish>   Print shell hook snippet
//!
//! Exit statuses: 0 success, 1 failure, 2 usage error.

use sigmaos_zoxide::{Zoxide, ZoxideError};
use std::env;
use std::process::exit;

const USAGE: &str = "sigmaos-zoxide — frecency directory jumper\n\
         \n\
         Usage: sigmaos-zoxide <command> [args...]\n\
         \n\
         Commands:\n\
         \x20 add <dir>              Record a directory visit\n\
         \x20 query <terms...>       Print matching dirs, best first\n\
         \x20 list                   List all tracked dirs by rank\n\
         \x20 remove <dir>           Forget a tracked directory\n\
         \x20 init <shell>           Print shell hook (bash|zsh|fish)\n\
         \x20 --help, -h             Show this help";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn need_arg<'a>(args: &'a [String], cmd: &str) -> &'a str {
    args.first().map(|s| s.as_str()).unwrap_or_else(|| {
        eprintln!("sigmaos-zoxide: {cmd} requires an argument");
        exit(2);
    })
}

fn run() -> Result<(), ZoxideError> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" || args[0] == "help" {
        help();
    }
    let cmd = args[0].as_str();
    let rest = &args[1..];

    match cmd {
        "init" => {
            let shell = need_arg(rest, "init");
            print!("{}", Zoxide::init_snippet(shell)?);
        }
        "add" => {
            let dir = need_arg(rest, "add");
            let canon = Zoxide::new().add(dir)?;
            println!("{canon}");
        }
        "query" | "z" => {
            let jump = rest.iter().any(|a| a == "--jump");
            let terms: Vec<&str> = rest
                .iter()
                .filter(|a| *a != "--jump")
                .map(|s| s.as_str())
                .collect();
            let hits = Zoxide::new().query(&terms)?;
            let limit = if jump { 1 } else { 10 };
            for e in hits.iter().take(limit) {
                println!("{}", e.path);
            }
            if hits.is_empty() {
                return Err(ZoxideError::MissingArgs("no match".into()));
            }
        }
        "list" => {
            for e in Zoxide::new().list()? {
                println!("{}\t{}\t{}", e.path, e.count, e.last_access);
            }
        }
        "remove" | "rm" => {
            let dir = need_arg(rest, "remove");
            if Zoxide::new().remove(dir)? {
                println!("removed {dir}");
            } else {
                eprintln!("sigmaos-zoxide: {dir} not tracked");
                exit(1);
            }
        }
        other => {
            eprintln!("sigmaos-zoxide: unrecognized command: {other}");
            usage();
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        match e {
            ZoxideError::MissingArgs(m) if m == "no match" => exit(1),
            _ => {
                eprintln!("sigmaos-zoxide: {e}");
                exit(1);
            }
        }
    }
}
