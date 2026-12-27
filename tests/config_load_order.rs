//! README claim: configuration loads from built-in defaults, `config/default.toml`,
//! `config/{RUN_MODE}.toml`, `config/local.toml`, then `SMSKIT__` variables, where
//! the prefix and nested keys are separated by `__` (for example `SMSKIT__SERVER__PORT`).
//!
//! `AppConfig::load` reads `config/` relative to the working directory and the
//! environment of the process, so this file holds ONE test: it is the only code
//! in its test binary that touches either.

use smskit::AppConfig;
use std::fs;

#[test]
fn load_applies_defaults_then_files_then_run_mode_then_local_then_env() {
    let dir = std::env::temp_dir().join(format!("smskit-config-load-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("config")).unwrap();

    // Layer 1: built-in defaults only (no files, no variables).
    // SAFETY: this is the only test in this binary, so nothing else reads or
    // writes the environment or the working directory concurrently.
    unsafe {
        std::env::remove_var("RUN_MODE");
        std::env::remove_var("SMSKIT__SERVER__PORT");
        std::env::remove_var("SMSKIT__SERVER__HOST");
        std::env::remove_var("SMSKIT__SERVER__TIMEOUT_SECONDS");
    }
    std::env::set_current_dir(&dir).unwrap();
    let defaults = AppConfig::load().unwrap();
    assert_eq!(defaults.server.port, 3000, "built-in default port");
    assert_eq!(defaults.server.host, "0.0.0.0");
    assert_eq!(defaults.server.timeout_seconds, 30);

    // Layer 2: config/default.toml beats the built-in defaults.
    fs::write(
        dir.join("config/default.toml"),
        "[server]\nhost = \"file-default\"\nport = 4001\ntimeout_seconds = 41\n",
    )
    .unwrap();
    let c = AppConfig::load().unwrap();
    assert_eq!(c.server.port, 4001);
    assert_eq!(c.server.host, "file-default");
    assert_eq!(c.server.timeout_seconds, 41);

    // Layer 3: config/{RUN_MODE}.toml beats default.toml.
    fs::write(
        dir.join("config/staging.toml"),
        "[server]\nhost = \"run-mode\"\nport = 4002\n",
    )
    .unwrap();
    unsafe { std::env::set_var("RUN_MODE", "staging") };
    let c = AppConfig::load().unwrap();
    assert_eq!(c.server.port, 4002);
    assert_eq!(c.server.host, "run-mode");
    assert_eq!(
        c.server.timeout_seconds, 41,
        "keys the run-mode file omits stay from default.toml"
    );

    // Layer 4: config/local.toml beats the run-mode file.
    fs::write(dir.join("config/local.toml"), "[server]\nport = 4003\n").unwrap();
    let c = AppConfig::load().unwrap();
    assert_eq!(c.server.port, 4003);
    assert_eq!(c.server.host, "run-mode");

    // Layer 5: SMSKIT__ variables beat every file; `__` separates nested keys.
    unsafe { std::env::set_var("SMSKIT__SERVER__PORT", "4004") };
    let c = AppConfig::load().unwrap();
    assert_eq!(c.server.port, 4004);
    assert_eq!(c.server.host, "run-mode");

    // A different RUN_MODE must not read the staging file.
    unsafe { std::env::set_var("RUN_MODE", "production") };
    let c = AppConfig::load().unwrap();
    assert_eq!(c.server.host, "file-default");

    std::env::set_current_dir(std::env::temp_dir()).unwrap();
    let _ = fs::remove_dir_all(&dir);
}
