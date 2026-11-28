//! Helpers compartidos por los tests de integracion del binario.
// Cada binario de test usa un subconjunto distinto; sin esto `-D warnings` falla por dead_code.
#![allow(dead_code)]

use std::ffi::OsString;
use std::process::{Command, Output};

/// Quita del entorno del hijo `RUN_MODE` y `APP__*`, tanto los heredados como
/// los puestos ya en `cmd`. Sin distinguir mayusculas (Windows no las distingue
/// y `config::Environment` compara el prefijo en minusculas). No usa
/// `env_clear()`: en Windows el hijo necesita `SystemRoot` para Winsock.
pub fn isolate(cmd: &mut Command) {
    let mut keys: Vec<OsString> = std::env::vars_os().map(|(k, _)| k).collect();
    keys.extend(cmd.get_envs().map(|(k, _)| k.to_os_string()));
    for k in keys {
        let up = k.to_string_lossy().to_uppercase();
        if up == "RUN_MODE" || up.starts_with("APP__") {
            cmd.env_remove(&k);
        }
    }
}

/// Construye el comando con cwd en `dir`, aplica `pre` (simula entorno
/// heredado), aisla `RUN_MODE`/`APP__*` y, en Unix, la config del SO.
pub fn isolated_cmd(args: &[&str], dir: &std::path::Path, pre: &[(&str, &str)]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mc_cli"));
    cmd.args(args).current_dir(dir);
    for (k, v) in pre {
        cmd.env(k, v);
    }
    isolate(&mut cmd);
    #[cfg(unix)]
    cmd.env("XDG_CONFIG_HOME", dir).env("HOME", dir);
    cmd
}

/// Lanza el binario aislado. `extra` se aplica despues de `isolate`.
pub fn run_with_env(args: &[&str], extra: &[(&str, &str)]) -> Output {
    // El TempDir debe seguir vivo hasta que termine `output()`.
    let dir = tempfile::tempdir().expect("tempdir");
    let mut cmd = isolated_cmd(args, dir.path(), &[]);
    for (k, v) in extra {
        cmd.env(k, v);
    }
    cmd.output().expect("spawn mc_cli")
}

pub fn run(args: &[&str]) -> Output {
    run_with_env(args, &[])
}

pub fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}
