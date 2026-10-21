//! Root-owned controller; untrusted inventory and test processes always run as nobody.
//! This is the documented prebuilt-test trust boundary: POSIX permissions and cgroup limits,
//! not a hostile-code VM. Explicit provider file permissions still apply to the guest.
use crate::{contract, Result};
use serde_json::{json, Value};
use std::{
    ffi::CString,
    fs,
    io::{Read, Write},
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_: i32) {
    STOP.store(true, Ordering::SeqCst);
}

pub fn run(directory: &Path) -> Result<()> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("guest controller requires root".into());
    }
    // Ark is the controller's parent. If it disappears, finish the guest tree rather than
    // orphaning a test. The start-parent comparison closes the prctl registration race.
    let parent = unsafe { libc::getppid() };
    unsafe {
        if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 || libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) != 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, stop as *const () as libc::sighandler_t);
        if libc::getppid() != parent {
            STOP.store(true, Ordering::SeqCst);
        }
    }
    let task = contract::read_json(&directory.join("task.json"))?;
    contract::validate(&task, false)?;
    contract::save(
        &directory.join("controller.json"),
        &json!({"pid":std::process::id(),"start":contract::process_start(std::process::id())}),
    )?;
    let scratch = directory.join("scratch");
    fs::create_dir_all(&scratch)?;
    fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700))?;
    let scratch_c = CString::new(scratch.as_os_str().as_encoded_bytes())?;
    if unsafe { libc::chown(scratch_c.as_ptr(), 65534, 65534) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let deadline = Instant::now() + Duration::from_secs(task["resources"]["timeoutSeconds"].as_u64().unwrap());
    let limit = task["resources"]["maxPayloadBytes"].as_u64().unwrap();
    let listing = invoke(
        directory,
        &["feedback_signal", "--list", "--format", "terse"],
        "inventory",
        deadline,
        limit,
    )?;
    let listed = contract::inventory(&fs::read_to_string(directory.join("inventory.stdout"))?, true);
    let result = if listing["status"] != "exited" {
        listing
    } else if listing["exitCode"] != 0 || !contract::matches_inventory(&listed, &task["expectedTests"]) {
        json!({"status":"invalidInventory","exitCode":listing["exitCode"],"observedTests":listed})
    } else {
        let mut run = invoke(
            directory,
            &["feedback_signal", "--nocapture", "--test-threads=1"],
            "run",
            deadline,
            limit,
        )?;
        let observed = contract::inventory(&fs::read_to_string(directory.join("payload/stdout.log"))?, false);
        if run["status"] == "exited" {
            run["status"] = json!(if run["exitCode"] != 0 {
                "failed"
            } else if !contract::matches_inventory(&observed, &task["expectedTests"]) {
                "invalidInventory"
            } else {
                "passed"
            });
        }
        run["observedTests"] = json!(observed);
        run
    };
    contract::save(&directory.join("result.json"), &result)?;
    Ok(())
}

fn capture(
    mut reader: impl Read + Send + 'static,
    path: &Path,
    total: Arc<AtomicU64>,
    exceeded: Arc<AtomicBool>,
    limit: u64,
) -> Result<thread::JoinHandle<std::io::Result<()>>> {
    let mut file = contract::private_file(path)?;
    Ok(thread::spawn(move || {
        let mut buffer = [0u8; 16384];
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            let previous = total.fetch_add(n as u64, Ordering::SeqCst);
            let kept = limit.saturating_sub(previous).min(n as u64) as usize;
            file.write_all(&buffer[..kept])?;
            if kept < n {
                exceeded.store(true, Ordering::SeqCst);
            }
        }
        file.sync_all()
    }))
}

fn invoke(directory: &Path, args: &[&str], phase: &str, deadline: Instant, limit: u64) -> Result<Value> {
    let scratch = directory.join("scratch");
    let mut command = Command::new(directory.join("inputs/test-binary"));
    command
        .args(args)
        .current_dir(&scratch)
        .env_clear()
        .env(
            "PATH",
            std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin".into()),
        )
        .env("HOME", &scratch)
        .env("TMPDIR", &scratch)
        .env("SWEETTEST_DNA_DIR", directory.join("inputs"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(value) = std::env::var_os("LD_LIBRARY_PATH") {
        command.env("LD_LIBRARY_PATH", value);
    }
    let parent = unsafe { libc::getpid() };
    unsafe {
        command.pre_exec(move || {
            let fail = || std::io::Error::last_os_error();
            if libc::setsid() < 0
                || libc::setgroups(0, std::ptr::null()) != 0
                || libc::setgid(65534) != 0
                || libc::setuid(65534) != 0
            {
                return Err(fail());
            }
            // setuid clears the death signal; install it AFTER the credential transition.
            if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
                || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0
            {
                return Err(fail());
            }
            if libc::getppid() != parent {
                return Err(std::io::Error::other("controller disappeared"));
            }
            let core = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::setrlimit(libc::RLIMIT_CORE, &core) != 0 {
                return Err(fail());
            }
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    let total = Arc::new(AtomicU64::new(0));
    let exceeded = Arc::new(AtomicBool::new(false));
    let paths = if phase == "run" {
        (
            directory.join("payload/stdout.log"),
            directory.join("payload/stderr.log"),
        )
    } else {
        (directory.join("inventory.stdout"), directory.join("inventory.stderr"))
    };
    let stdout = capture(
        child.stdout.take().unwrap(),
        &paths.0,
        total.clone(),
        exceeded.clone(),
        limit,
    )?;
    let stderr = capture(child.stderr.take().unwrap(), &paths.1, total, exceeded.clone(), limit)?;
    let mut status = "exited";
    let exit;
    loop {
        if STOP.load(Ordering::SeqCst) {
            status = "interrupted";
        } else if exceeded.load(Ordering::SeqCst) {
            status = "payloadLimit";
        } else if Instant::now() >= deadline {
            status = "timedOut";
        }
        if status != "exited" {
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            child.kill().ok();
            exit = child.wait()?.code();
            break;
        }
        if let Some(result) = child.try_wait()? {
            exit = result.code();
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    // Kill the original process group even after a successful exit. Daemonized children
    // become ours (subreaper), and are killed and reaped before stdout is joined.
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    reap_descendants()?;
    stdout.join().map_err(|_| "stdout capture panicked")??;
    stderr.join().map_err(|_| "stderr capture panicked")??;
    if exceeded.load(Ordering::SeqCst) {
        status = "payloadLimit";
    }
    Ok(json!({"status":status,"exitCode":exit,"observedTests":[]}))
}

fn reap_descendants() -> Result<()> {
    let children_path = format!("/proc/self/task/{}/children", std::process::id());
    for _ in 0..500 {
        let children = fs::read_to_string(&children_path)?;
        for pid in children.split_whitespace() {
            if let Ok(pid) = pid.parse::<i32>() {
                unsafe {
                    libc::kill(pid, libc::SIGKILL);
                }
            }
        }
        let mut raw = 0;
        let waited = unsafe { libc::waitpid(-1, &mut raw, libc::WNOHANG) };
        if waited == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(10));
    }
    Err("runtime teardown failed: guest descendants remain".into())
}
