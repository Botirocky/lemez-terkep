use rayon::prelude::*;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Node {
    name: String,
    size: u64,
    dir: bool,
    children: Vec<Node>,
}

struct Ctx {
    dev: u64,
    depth: usize,
    files: AtomicU64,
    denied: AtomicU64,
}

fn scan(path: &Path, name: String, level: usize, ctx: &Ctx) -> Node {
    let entries: Vec<_> = match fs::read_dir(path) {
        Ok(rd) => rd.filter_map(Result::ok).collect(),
        Err(_) => {
            ctx.denied.fetch_add(1, Relaxed);
            Vec::new()
        }
    };
    let mut children: Vec<Node> = entries
        .par_iter()
        .filter_map(|e| {
            let meta = e.path().symlink_metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            if meta.is_dir() {
                if meta.dev() != ctx.dev {
                    return None;
                }
                Some(scan(&e.path(), name, level + 1, ctx))
            } else {
                ctx.files.fetch_add(1, Relaxed);
                Some(Node { name, size: meta.blocks() * 512, dir: false, children: Vec::new() })
            }
        })
        .collect();
    let size = children.iter().map(|c| c.size).sum::<u64>() + 4096;
    if level >= ctx.depth {
        children.clear();
    } else {
        children.sort_unstable_by(|a, b| b.size.cmp(&a.size));
    }
    Node { name, size, dir: true, children }
}

fn human(b: u64) -> String {
    let units = ["B", "K", "M", "G", "T"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{b} B") } else { format!("{v:.1} {}", units[i]) }
}

fn color(b: u64) -> &'static str {
    match b {
        b if b >= 1 << 30 => "\x1b[1;31m",
        b if b >= 100 << 20 => "\x1b[33m",
        b if b >= 1 << 20 => "\x1b[32m",
        _ => "\x1b[2m",
    }
}

fn bar(part: u64, whole: u64) -> String {
    let w = 20;
    let fill = if whole == 0 { 0.0 } else { part as f64 / whole as f64 * w as f64 };
    let full = fill as usize;
    let half = fill - full as f64 >= 0.5;
    format!("{}{}{}", "█".repeat(full), if half { "▌" } else { "" }, " ".repeat(w - full - half as usize))
}

fn print(node: &Node, prefix: &str, top: usize) {
    let shown = node.children.len().min(top);
    let rest: Vec<&Node> = node.children.iter().skip(top).collect();
    let has_rest = !rest.is_empty();
    for (i, c) in node.children.iter().take(shown).enumerate() {
        let last = i + 1 == shown && !has_rest;
        let pct = c.size as f64 / node.size.max(1) as f64 * 100.0;
        println!(
            "{prefix}{}{}{:>9}\x1b[0m {} {:>5.1}%  {}{}\x1b[0m",
            if last { "└─ " } else { "├─ " },
            color(c.size),
            human(c.size),
            bar(c.size, node.size),
            pct,
            if c.dir { "\x1b[1;34m" } else { "" },
            format!("{}{}", c.name, if c.dir { "/" } else { "" }),
        );
        print(c, &format!("{prefix}{}", if last { "   " } else { "│  " }), top);
    }
    if has_rest {
        let sum: u64 = rest.iter().map(|c| c.size).sum();
        println!("{prefix}└─ \x1b[2m{:>9} … még {} elem\x1b[0m", human(sum), rest.len());
    }
}

fn usage() -> ! {
    eprintln!("használat: lemez-terkep [MAPPA] [-d MÉLYSÉG] [-n DARAB]\n  -d  ennyi szintet mutat (alap: 2)\n  -n  szintenként ennyi elemet (alap: 10)");
    std::process::exit(2);
}

fn main() {
    let mut path = PathBuf::from(".");
    let (mut depth, mut top) = (2usize, 10usize);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut num = || args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| usage());
        match a.as_str() {
            "-d" => depth = num(),
            "-n" => top = num(),
            "-h" | "--help" => usage(),
            _ => path = PathBuf::from(a),
        }
    }
    let path = fs::canonicalize(&path).unwrap_or_else(|e| {
        eprintln!("{}: {e}", path.display());
        std::process::exit(1)
    });
    let meta = fs::metadata(&path).unwrap_or_else(|e| {
        eprintln!("{}: {e}", path.display());
        std::process::exit(1)
    });
    if !meta.is_dir() {
        eprintln!("{}: nem mappa", path.display());
        std::process::exit(1);
    }
    let ctx = Ctx { dev: meta.dev(), depth, files: AtomicU64::new(0), denied: AtomicU64::new(0) };
    let t = Instant::now();
    let root = scan(&path, path.display().to_string(), 0, &ctx);
    println!("{}{}\x1b[0m  \x1b[1;34m{}\x1b[0m", color(root.size), human(root.size), root.name);
    print(&root, "", top);
    let denied = ctx.denied.load(Relaxed);
    println!(
        "\n\x1b[2m{} fájl · {:.2} s{}\x1b[0m",
        ctx.files.load(Relaxed),
        t.elapsed().as_secs_f64(),
        if denied > 0 { format!(" · {denied} mappa nem olvasható") } else { String::new() }
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_units() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(1536), "1.5 K");
        assert_eq!(human(3 << 30), "3.0 G");
    }

    #[test]
    fn bar_width() {
        for p in [0, 1, 50, 99, 100] {
            assert_eq!(bar(p, 100).chars().count(), 20);
        }
    }
}
