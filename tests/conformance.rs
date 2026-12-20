#![forbid(unsafe_code)]
mod support;
use lambda::transpile;

#[test]
fn comments() {
    let src = " +- docs\n+-+ inner +-+\n-+ item\n-++ outer ++-\n++- a ++- b -++ c -++\nx+-y ++ hello\n\"++-\"";
    assert_eq!(
        transpile(src).unwrap().source,
        " //! docs\n/*! inner */\n/// item\n/** outer */\n/* a /* b */ c */\nx+-y // hello\n\"++-\""
    );
    for marker in ["++-", "-++", "+-+"] {
        assert_eq!(transpile(&format!("λ\n{marker}")).unwrap_err()[0].offset, 3);
    }
}
fn run(src: &str) {
    let dir = support::tempdir().unwrap();
    let t = transpile(src).unwrap();
    let rs = dir.path().join("fixture.rs");
    let exe = dir.path().join("fixture");
    std::fs::write(&rs, &t.source).unwrap();
    let out = std::process::Command::new("rustc")
        .args(["--edition=2024", "-o"])
        .arg(&exe)
        .arg(rs)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}\n{}",
        t.source,
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(std::process::Command::new(exe).status().unwrap().success());
}
#[test]
fn termination() {
    run(include_str!("syntax/termination.lm"))
}
#[test]
fn composites() {
    run(include_str!("data/composites.lm"))
}
#[test]
fn control() {
    run(include_str!("flow/control.lm"))
}
#[test]
fn contextual() {
    run(include_str!("contextual/items.lm"))
}
#[test]
fn macros() {
    run(include_str!("interoperability/macros.lm"))
}
#[test]
fn invalid_layout() {
    for src in [
        "fn absent()",
        "fn f()\n    if true",
        "fn f()\n    let x=1\n        x",
        "fn f()\n    if true\n        return\n      return",
        "fn f()\n    match x\n        _ =>",
        "fn f()\n    (]",
        "fn f()\n    let x =",
    ] {
        assert!(transpile(src).is_err(), "{src}")
    }
}
#[test]
fn locations() {
    let src =
        "fn main()\n    let λ = 1\n    if true\n        println!(\"{λ}\")\n    let n:u8 = false";
    let t = transpile(src).unwrap();
    let pos = t.source.find("false").unwrap();
    let (out, input) = t.map.iter().find(|(o, _)| o.contains(&pos)).unwrap();
    assert_eq!(input.start + pos - out.start, src.find("false").unwrap());
}

#[test]
fn cargo_interop_and_diagnostics() {
    use std::{fs, process::Command};
    let d = support::tempdir().unwrap();
    let cli = |dir: &std::path::Path, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lambda"))
            .current_dir(dir)
            .args(args)
            .env("CARGO_NET_OFFLINE", "true")
            .output()
            .unwrap()
    };
    assert!(cli(d.path(), &["new", "demo"]).status.success());
    let root = d.path().join("demo");
    let manifest = root.join("Cargo.toml");
    let mut toml = fs::read_to_string(&manifest)
        .unwrap()
        .parse::<toml::Table>()
        .unwrap();
    toml.entry("dependencies")
        .or_insert_with(|| toml::Table::new().into())
        .as_table_mut()
        .unwrap()
        .insert("serde_json".into(), "1".into());
    fs::write(manifest, toml::to_string(&toml).unwrap()).unwrap();
    let src = root.join("src/main.lm");
    fs::write(&src,"fn main()\n    let value = serde_json::json!({\"n\": 42})\n    println!(\"{}\", value[\"n\"])").unwrap();
    let o = cli(&root, &["run"]);
    assert_eq!(o.stdout, b"42\n", "{}", String::from_utf8_lossy(&o.stderr));
    for (code, line) in [
        (
            "fn main()\n    if true\n        return\n    let n:u8=false",
            4,
        ),
        ("fn main() {}\n+- late inner docs\nfn other() {}", 2),
        ("fn main()\n    let = 3", 2),
    ] {
        fs::write(&src, code).unwrap();
        let o = cli(&root, &["check"]);
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(
            !o.status.success() && err.contains(&format!("src/main.lm:{line}:")),
            "{err}"
        );
    }
}
#[test]
fn legacy_blocks() {
    run(include_str!("regressions/legacy.lm"))
}
