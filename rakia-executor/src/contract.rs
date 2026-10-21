use crate::Result;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn read_json(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

pub fn cid(value: &Value) -> Result<String> {
    // JSON null is a valid IPLD Null; to_ipld(Value) instead routes it through
    // serialize_unit, which ipld-core refuses. Deserialization preserves it.
    let ipld: ipld_core::ipld::Ipld = serde_json::from_value(value.clone())?;
    Ok(elohim_epr::cid::compute_cid(&elohim_epr::cbor::encode(&ipld)?).to_string())
}

pub fn hash(path: &Path) -> Result<(String, u64)> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut bytes = 0;
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
        bytes += n as u64;
    }
    Ok((hex::encode(digest.finalize()), bytes))
}

pub fn artifact(path: &Path) -> Result<Value> {
    let (sha256, bytes) = hash(path)?;
    // elohim-epr 0.1.0 predates raw_cid_from_sha256_hex. Until that canonical helper
    // is published, adapt the already computed SHA-256 using the CID library; the
    // cross-language golden vector pins this to epr's raw codec, never a new address.
    let digest = cid::multihash::Multihash::<64>::wrap(0x12, &hex::decode(&sha256)?)?;
    let raw_cid = cid::Cid::new_v1(0x55, digest);
    Ok(json!({"cid": raw_cid.to_string(), "sha256": sha256, "bytes": bytes}))
}

pub fn validate(value: &Value, receipt: bool) -> Result<()> {
    let schema: Value = serde_json::from_str(if receipt {
        include_str!("../schemas/compute-receipt.schema.json")
    } else {
        include_str!("../schemas/compute-task.schema.json")
    })?;
    let validator = jsonschema::validator_for(&schema)?;
    if let Err(error) = validator.validate(value) {
        return Err(format!(
            "unsupported {} at {}: {}",
            if receipt { "receipt" } else { "task" },
            error.instance_path,
            error
        )
        .into());
    }
    Ok(())
}

pub fn verify_artifact(path: &Path, declared: &Value) -> Result<()> {
    let actual = artifact(path)?;
    if ["cid", "sha256", "bytes"]
        .iter()
        .any(|field| actual[*field] != declared[*field])
    {
        return Err(format!("artifact mismatch: {}", path.display()).into());
    }
    Ok(())
}

pub fn save(path: &Path, value: &Value) -> Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = private_file(&temporary)?;
    serde_json::to_writer(&mut file, value)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    File::open(path.parent().ok_or("no parent directory")?)?.sync_all()?;
    Ok(())
}

pub fn private_file(path: &Path) -> Result<File> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    Ok(file)
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs()
}

/// Kernel incarnation prevents a recovered attempt from signaling a recycled PID.
pub fn process_start(pid: u32) -> Option<String> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let fields: Vec<_> = stat.rsplit_once(") ")?.1.split_whitespace().collect();
    if fields.first() == Some(&"Z") {
        return None;
    }
    fields.get(19).map(|value| (*value).to_owned())
}

pub fn inventory(stdout: &str, listed: bool) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            if listed {
                line.strip_suffix(": test")
            } else {
                line.strip_prefix("test ").and_then(|line| line.strip_suffix(" ... ok"))
            }
        })
        .map(str::to_owned)
        .collect()
}

pub fn matches_inventory(observed: &[String], expected: &Value) -> bool {
    let mut observed = observed.to_vec();
    observed.sort();
    let mut expected: Vec<_> = expected
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    expected.sort();
    !observed.is_empty() && observed == expected
}
