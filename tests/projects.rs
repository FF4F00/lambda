#![forbid(unsafe_code)]
mod support;
use std::{fs, process::Command};
#[test]
fn project() {
    let d = support::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lambda"))
            .current_dir(d.path())
            .args(args)
            .output()
            .unwrap()
    };
    let ok = |args: &[&str]| {
        let o = run(args);
        assert!(o.status.success(), "{o:?}");
        o.stdout
    };
    ok(&["new", "app", "--backend", "cargo"]);
    let app = d.path().join("app");
    let call = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lambda"))
            .current_dir(&app)
            .args(args)
            .output()
            .unwrap()
    };
    let good = |args: &[&str]| {
        let o = call(args);
        assert!(o.status.success(), "{o:?}");
        o.stdout
    };
    assert_eq!(good(&["run"]), b"Hello, Lambda!\n");
    let rs = app.join("src/main.rs");
    let time = rs.metadata().unwrap().modified().unwrap();
    good(&["check"]);
    good(&["test"]);
    assert_eq!(rs.metadata().unwrap().modified().unwrap(), time);
    let src = app.join("src/main.lm");
    fs::write(&src, "mod native;\nfn main():\n    native::show();").unwrap();
    fs::write(
        app.join("src/native.rs"),
        "pub fn show(){println!(\"{}\",include_str!(\"asset.txt\"));}",
    )
    .unwrap();
    fs::write(app.join("src/asset.txt"), "changed").unwrap();
    assert_eq!(good(&["run"]), b"changed\n");
    let lm = app.join("src/x.lm");
    let x = lm.with_extension("rs");
    fs::write(&lm, "fn x() {}").unwrap();
    fs::write(&x, "mine").unwrap();
    assert!(!call(&["emit"]).status.success());
    assert_eq!(fs::read_to_string(&x).unwrap(), "mine");
    fs::remove_file(&x).unwrap();
    good(&["emit"]);
    fs::remove_file(lm).unwrap();
    good(&["emit"]);
    assert!(!x.exists());
    fs::write(&rs, "edited").unwrap();
    assert!(!call(&["emit"]).status.success());
    assert_eq!(fs::read_to_string(rs).unwrap(), "edited")
}
#[test]
fn fallback_and_dependency() {
    let d = support::tempdir().unwrap();
    let cli = env!("CARGO_BIN_EXE_lambda");
    let cmd = |path: &std::path::Path, args: &[&str]| {
        Command::new(cli)
            .current_dir(path)
            .args(args)
            .output()
            .unwrap()
    };
    for args in [
        &["new", "app", "--backend", "cargo"][..],
        &["new", "math", "--lib", "--backend", "cargo"],
    ] {
        assert!(cmd(d.path(), args).status.success())
    }
    let app = d.path().join("app");
    assert!(cmd(&app, &["add", "--path", "../math"]).status.success());
    fs::write(
        app.join("src/main.lm"),
        "fn main():\n    println!(\"{}\", math::add(1,2));",
    )
    .unwrap();
    fs::write(app.join("Lambda.toml"), "[build]\nbackend='blaze'").unwrap();
    let tools = d.path().join("tools");
    fs::create_dir(&tools).unwrap();
    let run = |args: &[&str]| {
        Command::new(cli)
            .args(args)
            .current_dir(&app)
            .env("PATH", &tools)
            .output()
            .unwrap()
    };
    let o = run(&["check"]);
    assert!(String::from_utf8_lossy(&o.stderr).contains("using Cargo"));
    let o = run(&["check", "--backend", "blaze"]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("unavailable"));
    let o = cmd(&app, &["run", "--backend", "cargo"]);
    assert_eq!(o.stdout, b"3\n", "{o:?}");
}
