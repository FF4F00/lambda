#![forbid(unsafe_code)]
mod diagnostics;
mod project;
use std::{env, fs, io::Write, path::Path};
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
fn emit(file: &str) -> Result<String, String> {
    if !file.ends_with(".lm") {
        return Err("expected .lm source".into());
    }
    let s = fs::read_to_string(file).map_err(|e| e.to_string())?;
    lambda::transpile(&s).map(|t| t.source).map_err(|ds| {
        let d = &ds[0];
        let p = &s[..d.offset];
        format!(
            "{file}:{}:{}: {}",
            p.lines().count() + usize::from(p.is_empty() || p.ends_with('\n')),
            p.rsplit('\n').next().unwrap().chars().count() + 1,
            d.message
        )
    })
}
fn run() -> Result<(), String> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let a = args.iter().map(String::as_str).collect::<Vec<_>>();
    match a.as_slice() {
        ["--version"] => println!("lambda {}", env!("CARGO_PKG_VERSION").replace('+', ".")),
        ["--help"] => println!(
            "lambda emit [--out NEW_DIR] | emit [FILE.lm [--out FILE.rs]] | new PATH [--lib|--bin] | init [PATH] | doctor | build | run | check | test | add | remove | update | clean."
        ),
        ["emit", f] => print!("{}", emit(f)?),
        ["emit", f, "--out", p] if Path::new(p).extension().is_some_and(|x| x == "rs") => {
            let s = emit(f)?;
            fs::File::create_new(p)
                .and_then(|mut w| w.write_all(s.as_bytes()))
                .map_err(|e| e.to_string())?
        }
        _ => return project::run(&a).map_err(|e| e.to_string()),
    }
    Ok(())
}
