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
    let rs = app.join(".lambda/rust/src/main.rs");
    assert!(!app.join("src/main.rs").exists());
    assert!(!app.join("tests/smoke.rs").exists());
    assert!(app.join(".lambda/rust/tests/smoke.rs").exists());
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
    let hidden = app.join(".lambda/rust/src/x.rs");
    assert!(hidden.exists() && !x.exists());
    fs::remove_file(lm).unwrap();
    good(&["emit"]);
    assert!(!x.exists() && !hidden.exists());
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
    fs::rename(app.join(".lambda/v2"), app.join(".lambda/pending-v2")).unwrap();
    fs::write(
        app.join("src/main.lm"),
        "fn main():\n    println!(\"workspace\");",
    )
    .unwrap();
    let result = cli(&["run", "-p", "member"]);
    assert_eq!(result.stdout, b"workspace\n", "{result:?}");
    assert!(!app.join(".lambda/pending-v2").exists());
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
    let reg = app.join(".lambda/v2");
    fs::write(reg, "src/../../untouched.lm\tbad\n").unwrap();
    assert!(!emit());
    assert_eq!(fs::read_to_string(victim).unwrap(), "mine");
}

#[test]
fn hidden_targets() {
    let dir = support::tempdir().unwrap();
    let root = dir.path();
    let cli = |path: &std::path::Path, args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_lambda"))
            .current_dir(path)
            .args(args)
            .output()
            .unwrap();
        assert!(o.status.success(), "{o:?}");
        o.stdout
    };
    cli(root, &["new", "demo"]);
    let app = root.join("demo");
    for name in ["examples", "src/bin", "assets", "src/math"] {
        fs::create_dir_all(app.join(name)).unwrap()
    }
    fs::write(app.join("src/math/mod.lm"), "pub fn n()->u32\n    42").unwrap();
    fs::write(app.join("assets/name.txt"), "hidden").unwrap();
    fs::write(
        app.join("src/main.lm"),
        r#"mod math
fn main()
    println!("{} {}",include_str!("../assets/name.txt"),math::n())"#,
    )
    .unwrap();
    fs::write(
        app.join("src/bin/second.lm"),
        "fn main() { println!(\"second\") }",
    )
    .unwrap();
    fs::write(
        app.join("examples/first.lm"),
        "fn main() { println!(\"first\") }",
    )
    .unwrap();
    fs::write(app.join("tests/extra.lm"), "#[test]\nfn another() {}").unwrap();
    assert_eq!(cli(&app, &["run", "--bin", "demo"]), b"hidden 42\n");
    assert_eq!(cli(&app, &["run", "--example", "first"]), b"first\n");
    assert_eq!(cli(&app, &["run", "--bin", "second"]), b"second\n");
    assert!(String::from_utf8_lossy(&cli(&app, &["test", "--locked"])).contains("another ... ok"));
    for entry in [
        "src/main",
        "src/math/mod",
        "src/bin/second",
        "examples/first",
        "tests/extra",
        "tests/smoke",
    ] {
        assert!(!app.join(format!("{entry}.rs")).exists());
        assert!(app.join(format!(".lambda/rust/{entry}.rs")).is_file());
    }
    fs::remove_file(app.join("src/bin/second.lm")).unwrap();
    cli(&app, &["check", "--all-targets"]);
    assert!(!app.join(".lambda/rust/src/bin/second.rs").exists());
}
#[test]
fn migrate_verified_only() {
    use sha2::{Digest, Sha256};
    let d = support::tempdir().unwrap();
    let app = d.path();
    fs::create_dir(app.join(".lambda")).unwrap();
    fs::create_dir(app.join("src")).unwrap();
    let manifest = "# keep me\n[package]\nname='oldapp'\nversion='0.1.0'\nedition='2024'\n";
    fs::write(app.join("Cargo.toml"), manifest).unwrap();
    fs::write(app.join("src/main.lm"), "fn main()\n    println!(\"new\")").unwrap();
    let old = "// generated by lambda from src/main.lm\nfn main() {}";
    fs::write(
        app.join(".lambda/v1"),
        format!("src/main.lm\t{:x}\n", Sha256::digest(old)),
    )
    .unwrap();
    let old_path = app.join("src/main.rs");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_lambda"))
            .current_dir(app)
            .arg("run")
            .output()
            .unwrap()
    };
    fs::write(&old_path, "user edits").unwrap();
    assert!(!run().status.success());
    assert_eq!(fs::read_to_string(&old_path).unwrap(), "user edits");
    assert_eq!(
        fs::read_to_string(app.join("Cargo.toml")).unwrap(),
        manifest
    );
    fs::write(&old_path, old).unwrap();
    let o = run();
    assert_eq!(o.stdout, b"new\n", "{o:?}");
    assert!(!old_path.exists());
    assert!(
        fs::read_to_string(app.join("Cargo.toml"))
            .unwrap()
            .contains("# keep me")
    );
}

#[test]
fn init_and_recreate_hidden_cache() {
    let d = support::tempdir().unwrap();
    let app = d.path().join("empty");
    fs::create_dir(&app).unwrap();
    let cli = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_lambda"))
            .current_dir(&app)
            .args(args)
            .output()
            .unwrap();
        assert!(o.status.success(), "{o:?}");
        o.stdout
    };
    cli(&["init"]);
    assert!(app.join("src/main.lm").exists());
    assert!(!app.join("src/main.rs").exists());
    fs::remove_dir_all(app.join(".lambda")).unwrap();
    assert_eq!(cli(&["run", "--locked"]), b"Hello, Lambda!\n");
    assert!(!app.join("src/main.rs").exists());
}

#[test]
fn custom_target_and_native_files() {
    let d = support::tempdir().unwrap();
    let app = d.path();
    fs::create_dir(app.join("src")).unwrap();
    fs::write(app.join("Cargo.toml"),"[package]\nname='tool'\nversion='0.1.0'\nedition='2024'\n[[bin]]\nname='custom'\npath='src/start.rs'\ntest=false\n").unwrap();
    fs::write(
        app.join("src/start.lm"),
        "mod other\nfn main()\n    other::run()",
    )
    .unwrap();
    let original = "pub fn run(){println!(\"original\");}";
    fs::write(app.join("src/other.rs"), original).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_lambda"))
            .current_dir(app)
            .args(["run", "--bin", "custom"])
            .output()
            .unwrap()
    };
    let o = run();
    assert_eq!(o.stdout, b"original\n", "{o:?}");
    assert_eq!(
        fs::read_to_string(app.join("src/other.rs")).unwrap(),
        original
    );
    assert!(!app.join("src/start.rs").exists());
    let manifest = fs::read_to_string(app.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("test=false"));
    assert_eq!(run().stdout, b"original\n");
    assert_eq!(
        fs::read_to_string(app.join("Cargo.toml")).unwrap(),
        manifest
    );
}

#[test]
fn init_preserves_native_and_repository_files() {
    let d = support::tempdir().unwrap();
    let init = |root: &std::path::Path| {
        let o = Command::new(env!("CARGO_BIN_EXE_lambda"))
            .current_dir(root)
            .arg("init")
            .output()
            .unwrap();
        assert!(o.status.success(), "{o:?}");
    };
    let root = d.path().join("native");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() { /* mine */ }").unwrap();
    init(&root);
    assert_eq!(
        fs::read_to_string(root.join("src/main.rs")).unwrap(),
        "fn main() { /* mine */ }"
    );
    let root = d.path().join("fresh");
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join("README.md"), "my readme").unwrap();
    init(&root);
    assert_eq!(
        fs::read_to_string(root.join("README.md")).unwrap(),
        "my readme"
    );
    assert!(root.join("src/main.lm").exists());
    assert!(!root.join("src/main.rs").exists());
}
