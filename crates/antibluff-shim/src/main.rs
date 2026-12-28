//! The AntiBluff CLI shim: a binary installed onto `PATH` under package-manager names
//! (npm, yarn, pnpm, pip, pip3, uv, brew). It intercepts install commands, stages the
//! downloads, asks the running app over local IPC for a verdict, then execs the real tool.

mod exec;
mod ipc_client;
mod staging;
mod targets;

use antibluff_ipc::{APP_NAME, env_var};
use anyhow::Result;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Run the flow and exit with its status code, printing shim errors on stderr in red.
fn main() {
    let exit_code = match run_shim() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("\x1b[31;1m[{APP_NAME} Error]\x1b[0m {e}");
            1
        }
    };
    std::process::exit(exit_code);
}

/// The interception flow: identify the invoked tool, extract its install targets, stage and
/// scan them through the app, then either block the install (exit 1) or exec the real tool.
/// `ANTIBLUFF_BYPASS=1` and non-install commands go straight to the real tool.
fn run_shim() -> Result<i32> {
    let mut args = env::args();
    let argv0 = args.next();
    let invoked_name = resolve_invoked_name(argv0.as_deref());
    let user_args: Vec<String> = args.collect();

    // Bypass if the env var is explicitly set by internal tooling
    if env::var(env_var("BYPASS")).ok().as_deref() == Some("1") {
        return exec::exec_real_tool(&invoked_name, &user_args);
    }

    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let plan = targets::extract_install_plan(&invoked_name, &user_args, &cwd);

    if !plan.targets.is_empty() {
        eprintln!(
            "\x1b[36;1m[{APP_NAME}]\x1b[0m Intercepted `{invoked_name}` installation of {} target(s): {}",
            plan.targets.len(),
            plan.targets.join(", ")
        );

        // Fetch each target with the package manager itself — download only, no extraction,
        // no lifecycle scripts — and scan what landed on disk. The real install below then
        // takes its copy from the same package-manager cache.
        let (scan_targets, staging_dir) =
            staging::stage_for_scan(&invoked_name, &plan.targets, &plan.staging_args);

        let allowed = ipc_client::request_pre_install_scan(
            &invoked_name,
            &user_args,
            &cwd.to_string_lossy(),
            &scan_targets,
        );

        // The staged copies served the scan; the real install reuses the package manager's
        // own cache, so removing them costs nothing.
        if let Some(dir) = &staging_dir {
            let _ = fs::remove_dir_all(dir);
        }

        if !allowed? {
            eprintln!(
                "\x1b[31;1m[{APP_NAME}] INSTALLATION BLOCKED:\x1b[0m Threat or critical CVE detected. {APP_NAME} stopped `{invoked_name}` from installing the package(s)."
            );
            return Ok(1);
        }

        eprintln!(
            "\x1b[32;1m[{APP_NAME}] VERIFIED & ALLOWED:\x1b[0m Handing off to `{invoked_name}`..."
        );
    }

    exec::exec_real_tool(&invoked_name, &user_args)
}

/// Determine which package manager name this shim was invoked under.
fn resolve_invoked_name(argv0: Option<&str>) -> String {
    env::var(env_var("SHIM_TOOL")).unwrap_or_else(|_| {
        argv0
            .and_then(|p| Path::new(p).file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("npm")
            .trim_end_matches(".exe")
            .to_string()
    })
}
