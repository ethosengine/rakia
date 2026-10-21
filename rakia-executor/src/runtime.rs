use crate::{contract, Result};
use fs2::FileExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    os::unix::{
        fs::{OpenOptionsExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub fn receipt_path(root: &Path, request: &str) -> Result<PathBuf> {
    if request.is_empty() {
        return Err("empty request action".into());
    }
    let root = if root.is_absolute() {
        root.to_owned()
    } else {
        std::env::current_dir()?.join(root)
    };
    Ok(root
        .join(hex::encode(Sha256::digest(request.as_bytes())))
        .join("receipt.json"))
}

fn lock(root: &Path) -> Result<File> {
    fs::create_dir_all(root)?;
    fs::set_permissions(root, fs::Permissions::from_mode(0o755))?;
    let file = OpenOptions::new()
        .create(true)
        .mode(0o600)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join(".lock"))?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.lock_exclusive()?;
    Ok(file)
}

/// Read the kernel's real inherited cgroup-v2 limits, including stricter ancestors.
/// A declaration in an environment variable is never evidence of enforcement.
pub fn capacity() -> Result<(u64, u64)> {
    let path = fs::read_to_string("/proc/self/cgroup")?;
    let relative = path
        .lines()
        .find_map(|line| line.strip_prefix("0::"))
        .ok_or("capacity unavailable: cgroup v2 required")?;
    let mount = Path::new("/sys/fs/cgroup");
    let full = mount.join(relative.trim_start_matches('/'));
    let mut directory = if full.is_dir() { full } else { mount.to_owned() };
    let mut cpu = u64::MAX;
    let mut memory = u64::MAX;
    loop {
        if let Ok(value) = fs::read_to_string(directory.join("cpu.max")) {
            let words: Vec<_> = value.split_whitespace().collect();
            if words.len() == 2 && words[0] != "max" {
                let quota: u64 = words[0].parse()?;
                let period: u64 = words[1].parse()?;
                if period == 0 {
                    return Err("invalid cgroup CPU period".into());
                }
                cpu = cpu.min(quota.saturating_mul(1000).div_ceil(period));
            }
        }
        if let Ok(value) = fs::read_to_string(directory.join("memory.max")) {
            if value.trim() != "max" {
                memory = memory.min(value.trim().parse()?);
            }
        }
        if directory == mount || !directory.pop() {
            break;
        }
    }
    if cpu == u64::MAX || memory == u64::MAX || cpu == 0 || memory == 0 {
        return Err("capacity unavailable: finite cgroup v2 CPU and memory ceilings required".into());
    }
    Ok((cpu, memory))
}

#[allow(clippy::too_many_arguments)]
pub fn run(
    task_path: &Path,
    binary: &Path,
    dna: &Path,
    root: &Path,
    ark: &Path,
    request: &str,
    grant: &str,
    recover_only: bool,
) -> Result<Value> {
    let task = contract::read_json(task_path)?;
    contract::validate(&task, false)?;
    if grant.is_empty() {
        return Err("empty grant action".into());
    }
    let task_cid = contract::cid(&task)?;
    let receipt = receipt_path(root, request)?;
    let root = receipt.parent().unwrap().parent().unwrap();
    let _lock = lock(root)?;
    if receipt.exists() {
        let saved = contract::read_json(&receipt)?;
        if saved["taskCid"] != task_cid || saved["requestAction"] != request || saved["grantAction"] != grant {
            return Err("recovered runtime receipt binding mismatch".into());
        }
        contract::validate(&saved, true)?;
        return Ok(saved);
    }
    let directory = receipt.parent().unwrap();
    let state_file = directory.join("started.json");
    if state_file.exists() {
        let state = contract::read_json(&state_file)?;
        if state["taskCid"] != task_cid || state["grantAction"] != grant || state["requestAction"] != request {
            return Err("interrupted runtime binding mismatch".into());
        }
        let started = state["startedAt"]
            .as_u64()
            .ok_or("invalid interrupted runtime start time")?;
        // A durable start is never permission to launch twice. Partial logs are evidence.
        settle_interrupted(directory)?;
        return finish(
            &task,
            &task_cid,
            request,
            grant,
            directory,
            started,
            json!({"status":"interrupted","exitCode":null,"observedTests":[]}),
        );
    }
    // Grant renewal is irrelevant to sealing an already-started attempt. Conversely,
    // evidence recovery must never become an alternate route to start a new guest.
    if recover_only {
        return Ok(Value::Null);
    }
    // Identity is checked before resource admission so the requester's parser-only probe
    // can use deliberately wrong artifacts without depending on its host's capacity.
    contract::verify_artifact(binary, &task["binary"])?;
    contract::verify_artifact(dna, &task["dna"])?;
    let executable = std::env::current_exe()?.canonicalize()?;
    let image = std::env::var("COMPUTE_RUNTIME_IMAGE").unwrap_or(format!("sha256:{}", contract::hash(&executable)?.0));
    if task["runtimeImage"] != image {
        return Err("runtime image incompatible: identity unavailable or different".into());
    }
    let (cpu, memory) = capacity()?;
    if cpu > task["resources"]["cpuMillis"].as_u64().unwrap()
        || memory > task["resources"]["memoryBytes"].as_u64().unwrap()
    {
        return Err(
            format!("actual cgroup ceiling exceeds offered task bound: cpuMillis={cpu} memoryBytes={memory}").into(),
        );
    }
    // The provider wrapper owns the evidence; only guest children drop privilege.
    if unsafe { libc::geteuid() } != 0 {
        return Err("runtime isolation requires root to drop guest UID/GID and supplementary groups".into());
    }
    fs::create_dir_all(directory)?;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o755))?;
    let payload = directory.join("payload");
    fs::create_dir_all(&payload)?;
    fs::set_permissions(&payload, fs::Permissions::from_mode(0o700))?;
    let inputs = directory.join("inputs");
    fs::create_dir_all(&inputs)?;
    fs::set_permissions(&inputs, fs::Permissions::from_mode(0o755))?;
    for (source, name, mode, field) in [
        (binary, "test-binary", 0o555, "binary"),
        (dna, "lamad.dna", 0o444, "dna"),
    ] {
        let destination = inputs.join(name);
        fs::copy(source, &destination)?;
        fs::set_permissions(&destination, fs::Permissions::from_mode(mode))?;
        contract::verify_artifact(&destination, &task[field])?;
    }
    contract::save(&directory.join("task.json"), &task)?;
    let mut guest_env = json!({});
    if let Ok(value) = std::env::var("LD_LIBRARY_PATH") {
        guest_env["LD_LIBRARY_PATH"] = json!(value);
    }
    let manifest = json!({"processes":[{"name":"stage", "artifact":{"pinned":{"sha256":contract::hash(&executable)?.0}}, "argv":["{artifact}","guest","--directory",directory], "env_scrub":true,"env":guest_env,"policy":{"restart":"temporary","shutdown":{"signal":15,"grace_ms":5000}}}]});
    contract::save(&directory.join("manifest.json"), &manifest)?;
    let manifest_cid = Command::new(ark)
        .args(["manifest", "cid", "--manifest"])
        .arg(directory.join("manifest.json"))
        .output()?;
    if !manifest_cid.status.success() {
        return Err(format!(
            "ark manifest refused: {}",
            String::from_utf8_lossy(&manifest_cid.stderr)
        )
        .into());
    }
    let berth = json!({"manifest":String::from_utf8(manifest_cid.stdout)?.trim(),"data_root":directory,"artifacts":{"stage":executable},"log_level":"error"});
    contract::save(&directory.join("berth.json"), &berth)?;
    let started = contract::now();
    contract::save(
        &state_file,
        &json!({"taskCid":task_cid,"requestAction":request,"grantAction":grant,"startedAt":started}),
    )?;
    let mut command = Command::new(ark);
    command
        .args(["run", "--manifest"])
        .arg(directory.join("manifest.json"))
        .arg("--berth")
        .arg(directory.join("berth.json"))
        .stdin(Stdio::null())
        .stdout(contract::private_file(&directory.join("ark.stdout"))?)
        .stderr(contract::private_file(&directory.join("ark.stderr"))?);
    // If the executor dies, ark receives a graceful shutdown and records the death.
    let parent_pid = unsafe { libc::getpid() };
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::getppid() != parent_pid {
                return Err(std::io::Error::other("executor disappeared before supervisor launch"));
            }
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    contract::save(
        &directory.join("supervisor.json"),
        &json!({"pid":child.id(),"start":contract::process_start(child.id())}),
    )?;
    let deadline = Instant::now() + Duration::from_secs(task["resources"]["timeoutSeconds"].as_u64().unwrap() + 30);
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if Instant::now() >= deadline {
            unsafe {
                libc::kill(child.id() as i32, libc::SIGTERM);
            }
            thread::sleep(Duration::from_secs(6));
            child.kill().ok();
            child.wait()?;
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    let result = if directory.join("result.json").exists() {
        contract::read_json(&directory.join("result.json"))?
    } else {
        json!({"status":"interrupted","exitCode":null,"observedTests":[]})
    };
    finish(&task, &task_cid, request, grant, directory, started, result)
}

fn finish(
    task: &Value,
    task_cid: &str,
    request: &str,
    grant: &str,
    directory: &Path,
    started: u64,
    result: Value,
) -> Result<Value> {
    let mut receipt = task.clone();
    receipt.as_object_mut().unwrap().remove("resources");
    receipt.as_object_mut().unwrap().remove("invocation");
    for (name, value) in [
        ("taskCid", json!(task_cid)),
        ("requestAction", json!(request)),
        ("grantAction", json!(grant)),
        ("startedAt", json!(started)),
        ("completedAt", json!(contract::now())),
    ] {
        receipt[name] = value;
    }
    if receipt.get("retention").is_none() {
        receipt["retention"] = json!({"maxAgeSeconds":86400,"maxRuns":5,"expireWhen":"either"});
    }
    for name in ["status", "exitCode", "observedTests"] {
        receipt[name] = result[name].clone();
    }
    let witness_dir = directory.join("ark/witnesses");
    let mut witnesses = Vec::new();
    if witness_dir.exists() {
        let mut paths = fs::read_dir(witness_dir)?.collect::<std::io::Result<Vec<_>>>()?;
        paths.sort_by_key(|entry| entry.file_name());
        for path in paths {
            if path.path().extension().is_some_and(|s| s == "json") {
                witnesses.push(contract::read_json(&path.path())?);
            }
        }
    }
    // A controller's optimistic output without ark death evidence is never a pass.
    if witnesses.is_empty() {
        receipt["status"] = json!("interrupted");
        receipt["exitCode"] = Value::Null;
    }
    receipt["witness"] = json!(witnesses);
    let payload = directory.join("payload");
    fs::create_dir_all(&payload)?;
    contract::save(&payload.join("witness.json"), &receipt["witness"])?;
    let mut logs = Vec::new();
    for name in ["stdout.log", "stderr.log", "witness.json"] {
        let path = payload.join(name);
        if !path.exists() {
            File::create(&path)?;
        }
        let mut descriptor = contract::artifact(&path)?;
        descriptor["name"] = json!(name);
        logs.push(descriptor);
    }
    receipt["logs"] = json!(logs);
    contract::validate(&receipt, true)?;
    contract::save(&directory.join("receipt.json"), &receipt)?;
    Ok(receipt)
}

pub fn cleanup(root: &Path) -> Result<()> {
    let _lock = lock(root)?;
    let mut rows = Vec::new();
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path.join("receipt.json").is_file() {
            rows.push((path.clone(), contract::read_json(&path.join("receipt.json"))?));
        }
    }
    for (path, receipt) in &rows {
        let policy = &receipt["retention"];
        let newer = rows
            .iter()
            .filter(|(_, other)| {
                ["requester", "provider", "project", "taskKind"]
                    .iter()
                    .all(|field| other[*field] == receipt[*field])
                    && (other["completedAt"].as_u64(), other["requestAction"].as_str())
                        > (receipt["completedAt"].as_u64(), receipt["requestAction"].as_str())
            })
            .count() as u64;
        let mut predicates = Vec::new();
        if let Some(age) = policy["maxAgeSeconds"].as_u64() {
            predicates.push(contract::now() >= receipt["completedAt"].as_u64().unwrap().saturating_add(age));
        }
        if let Some(count) = policy["maxRuns"].as_u64() {
            predicates.push(newer >= count);
        }
        let expired = !predicates.is_empty()
            && if policy["expireWhen"] == "both" {
                predicates.iter().all(|p| *p)
            } else {
                predicates.iter().any(|p| *p)
            };
        if expired {
            for name in ["payload", "inputs", "scratch", "ark"] {
                let target = path.join(name);
                if target.exists() {
                    fs::remove_dir_all(target)?;
                }
            }
            for name in ["ark.stdout", "ark.stderr", "inventory.stdout", "inventory.stderr"] {
                let target = path.join(name);
                if target.exists() {
                    fs::remove_file(target)?;
                }
            }
        }
    }
    Ok(())
}

fn settle_interrupted(directory: &Path) -> Result<()> {
    // Both records are provider-owned; never infer a PID from requester input.
    for name in ["supervisor.json", "controller.json"] {
        let path = directory.join(name);
        if !path.exists() {
            continue;
        }
        let process = contract::read_json(&path)?;
        let pid = process["pid"].as_u64().ok_or("invalid runtime PID record")? as u32;
        let Some(start) = process["start"].as_str() else {
            continue;
        };
        let live = || contract::process_start(pid).as_deref() == Some(start);
        if !live() {
            continue;
        }
        unsafe {
            libc::kill(pid as i32, libc::SIGTERM);
        }
        for _ in 0..800 {
            if !live() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if live() {
            return Err("interrupted runtime still alive; refusing to seal mutable output".into());
        }
    }
    Ok(())
}
