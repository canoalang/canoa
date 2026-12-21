//! Lab L3: the check, the throughput comparison and the trap check.
//!
//!   lab compare <handler> <api> [--seconds N] [--pairs N] [--connections N]
//!   lab trap <trap-server>
//!
//! A server is an executable that reads `PORT` and listens on 127.0.0.1. `CPUS_SERVER` (a `taskset` list) pins it.

#[path = "../load.rs"]
mod load;

use std::{
    env,
    process::{Child, Command, Stdio},
    time::Duration,
};

struct Kind {
    name: &'static str,
    path: &'static str,
}

const KINDS: [Kind; 3] = [
    Kind { name: "page", path: "/" },
    Kind { name: "list", path: "/api/todos" },
    Kind { name: "summary", path: "/api/summary" },
];

struct Server {
    child: Child,
    addr: String,
}

impl Server {
    /// Starts `exe` on a free port and waits until it answers.
    async fn start(exe: &str) -> Result<Server, String> {
        let port = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?.local_addr().unwrap().port();
        let mut command = match env::var("CPUS_SERVER") {
            Ok(cpus) => {
                let mut c = Command::new("taskset");
                c.args(["-c", &cpus, exe]);
                c
            }
            Err(_) => Command::new(exe),
        };
        let child = command.env("PORT", port.to_string()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("{exe}: {e}"))?;
        let mut server = Server { child, addr: format!("127.0.0.1:{port}") };
        for _ in 0..100 {
            if load::once(&server.addr, &load::get("/")).await.is_ok() {
                return Ok(server);
            }
            if server.child.try_wait().map_err(|e| e.to_string())?.is_some() {
                return Err(format!("{exe} ended before it answered"));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err(format!("{exe} does not answer at {}", server.addr))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n % 2 == 1 { values[n / 2] } else { (values[n / 2 - 1] + values[n / 2]) / 2.0 }
}

fn option(args: &[String], name: &str, default: usize) -> usize {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(default)
}

async fn compare(args: &[String]) -> Result<(), String> {
    let (seconds, pairs, connections) = (option(args, "--seconds", 5), option(args, "--pairs", 11), option(args, "--connections", 32));
    let handler = Server::start(&args[0]).await?;
    let api = Server::start(&args[1]).await?;
    println!("handler {}, api {}", handler.addr, api.addr);

    // The check: one request of each kind goes to both servers; the status and the body must be equal.
    for kind in &KINDS {
        let request = load::get(kind.path);
        let (a, b) = (load::once(&handler.addr, &request).await?, load::once(&api.addr, &request).await?);
        if a.status != 200 || a.status != b.status || a.body != b.body {
            return Err(format!(
                "the answers differ: {} {}\n  handler {} {:?}\n  api     {} {:?}",
                kind.name, kind.path, a.status, String::from_utf8_lossy(&a.body), b.status, String::from_utf8_lossy(&b.body)
            ));
        }
        println!("check {:<8} {} equal, {} bytes", kind.name, kind.path, a.body.len());
    }

    // The time: each kind alone; in each pair first the handler, then api; the first pair is dropped.
    println!("{pairs} pairs of runs of {seconds} s, {connections} connections, the first pair dropped\n");
    println!("{:<8} {:>12} {:>12} {:>12} {:>12} {:>8}", "kind", "handler med", "api med", "handler min-max", "api min-max", "ratio");
    let length = Duration::from_secs(seconds as u64);
    for kind in &KINDS {
        let request = load::get(kind.path);
        let (mut h, mut a) = (Vec::new(), Vec::new());
        for pair in 0..pairs {
            let first = load::run(&handler.addr, &request, 200, connections, length).await?.throughput();
            let second = load::run(&api.addr, &request, 200, connections, length).await?.throughput();
            println!("  {} pair {pair}: handler {first:.0} req/s, api {second:.0} req/s", kind.name);
            if pair > 0 {
                h.push(first);
                a.push(second);
            }
        }
        let range = |v: &[f64]| format!("{:.0}-{:.0}", v.iter().cloned().fold(f64::MAX, f64::min), v.iter().cloned().fold(0.0, f64::max));
        let (hr, ar) = (range(&h), range(&a));
        let (hm, am) = (median(&mut h), median(&mut a));
        println!("{:<8} {hm:>12.0} {am:>12.0} {hr:>12} {ar:>12} {:>8.3}", kind.name, hm / am);
    }
    Ok(())
}

/// A trap answers 500 with `internal error`, and the next request works.
async fn trap(args: &[String]) -> Result<(), String> {
    let server = Server::start(&args[0]).await?;
    let before = load::once(&server.addr, &load::get("/")).await?;
    let trapped = load::once(&server.addr, &load::get("/trap")).await?;
    let after = load::once(&server.addr, &load::get("/")).await?;
    let text = |a: &load::Answer| format!("{} {:?}", a.status, String::from_utf8_lossy(&a.body));
    println!("GET /      {}\nGET /trap  {}\nGET /      {}", text(&before), text(&trapped), text(&after));
    if (before.status, trapped.status, after.status) != (200, 500, 200) || trapped.body != b"internal error" {
        return Err("a trap must answer 500 `internal error`, and the next request 200".into());
    }
    println!("ok");
    Ok(())
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("compare") if args.len() >= 3 => compare(&args[1..]).await,
        Some("trap") if args.len() >= 2 => trap(&args[1..]).await,
        _ => Err("usage: lab compare <handler> <api> [--seconds N] [--pairs N] [--connections N] | lab trap <server>".into()),
    };
    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
