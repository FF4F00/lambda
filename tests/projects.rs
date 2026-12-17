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
    ok(&["new", "app"]);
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
    good(&["build"]);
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
fn cargo_and_dependency() {
    let d = support::tempdir().unwrap();
    let cli = env!("CARGO_BIN_EXE_lambda");
    let cmd = |path: &std::path::Path, args: &[&str]| {
        Command::new(cli)
            .current_dir(path)
            .args(args)
            .output()
            .unwrap()
    };
    for args in [&["new", "app"][..], &["new", "math", "--lib"]] {
        assert!(cmd(d.path(), args).status.success())
    }
    let app = d.path().join("app");
    assert!(cmd(&app, &["add", "--path", "../math"]).status.success());
    fs::write(
        app.join("src/main.lm"),
        "fn main():\n    println!(\"{}\", math::add(1,2));",
    )
    .unwrap();
    assert!(!cmd(&app, &["check", "--backend", "other"]).status.success());
    let o = cmd(&app, &["run"]);
    assert_eq!(o.stdout, b"3\n", "{o:?}");
}
#[test]
fn portability() {
    let d = support::tempdir().unwrap();
    let root = d.path();
    let cli = |dir: &std::path::Path, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lambda"))
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap()
    };
    assert!(cli(root, &["new", "demo"]).status.success());
    let app = root.join("demo");
    let src = app.join("src/main.lm");
    fs::write(&src, "fn main():\n    let x:u8 = true;").unwrap();
    let result = cli(&app, &["check"]);
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("src/main.lm:2:"),
        "{result:?}"
    );
    fs::write(
        &src,
        "fn main():\n    println!(\"{}\",include_str!(\"a.txt\"));",
    )
    .unwrap();
    fs::write(app.join("src/a.txt"), "asset").unwrap();
    fs::write(app.join(".env"), "secret").unwrap();
    fs::write(app.join("build.rs"), "fn main() {}").unwrap();
    let out = root.join("export here");
    let r = cli(&app, &["emit", "--out", "../export here"]);
    assert!(r.status.success(), "{r:?}");
    assert!(!out.join(".env").exists());
    assert!(!out.join("src/main.lm").exists());
    assert_eq!(
        Command::new("cargo")
            .args(["run", "--locked"])
            .current_dir(out)
            .output()
            .unwrap()
            .stdout,
        b"asset\n"
    );
    assert!(
        !cli(&app, &["emit", "--out", "../export here"])
            .status
            .success()
    );
}
#[test]
fn workspace_recovery() {
    let d = support::tempdir().unwrap();
    let root = d.path();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lambda"))
            .args(args)
            .current_dir(root)
            .output()
            .unwrap()
    };
    assert!(cli(&["new", "member"]).status.success());
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers=['member']\nresolver='3'",
    )
    .unwrap();
    let app = root.join("member");
    fs::rename(app.join(".lambda/v1"), app.join(".lambda/pending")).unwrap();
    fs::write(
        app.join("src/main.lm"),
        "fn main():\n    println!(\"workspace\");",
    )
    .unwrap();
    let result = cli(&["run", "-p", "member"]);
    assert_eq!(result.stdout, b"workspace\n", "{result:?}");
    assert!(!app.join(".lambda/pending").exists());
}
#[cfg(unix)]
#[test]
fn protections() {
    use std::os::unix::fs::symlink;
    let d = support::tempdir().unwrap();
    let root = d.path();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lambda"))
            .args(args)
            .current_dir(root)
            .output()
            .unwrap()
    };
    assert!(cli(&["new", "app"]).status.success());
    let app = root.join("app");
    let emit = || {
        Command::new(env!("CARGO_BIN_EXE_lambda"))
            .arg("emit")
            .current_dir(&app)
            .output()
            .unwrap()
            .status
            .success()
    };
    let victim = root.join("untouched.rs");
    fs::write(&victim, "mine").unwrap();
    let link = app.join("src/link.rs");
    symlink(&victim, &link).unwrap();
    assert!(!emit());
    fs::remove_file(link).unwrap();
    let lock = fs::File::open(app.join(".lambda/lock")).unwrap();
    lock.lock().unwrap();
    assert!(!emit());
    drop(lock);
    assert!(emit());
    let reg = app.join(".lambda/v1");
    fs::write(reg, "src/../../untouched.lm\tbad\n").unwrap();
    assert!(!emit());
    assert_eq!(fs::read_to_string(victim).unwrap(), "mine");
}
