#!/usr/bin/env bash
# Publish the rakia crates (rakia-core, rakia-brit) to the internal Nexus
# registry (`elohim`). Mirrors elohim's cargo-publish-epr.sh.
#
# Idempotent and 409-safe: if a crate's version is already on the index, that
# crate is a no-op success — so the stage can run on every main build and only
# actually publishes when the workspace version is bumped.
#
# Auth: a Nexus npm Bearer token authenticates cross-format, so the simplest
# path is to bind the CI's npm token to NEXUS_NPM_TOKEN and this derives the
# cargo header. (The token's Nexus user must hold repository-view add/read on
# cargo-internal — role `cargo-deployer`; without it, publish gets a 403 even
# though the token authenticates.) Override path: set
# CARGO_REGISTRIES_ELOHIM_TOKEN directly (e.g. a User Token as `Basic <base64>`)
# and it is used verbatim.
set -euo pipefail

if [ -z "${CARGO_REGISTRIES_ELOHIM_TOKEN:-}" ] && [ -n "${NEXUS_NPM_TOKEN:-}" ]; then
  export CARGO_REGISTRIES_ELOHIM_TOKEN="Bearer ${NEXUS_NPM_TOKEN}"
fi

REPO_ROOT="${GITHUB_WORKSPACE:-$(git rev-parse --show-toplevel)}"
INDEX_BASE="https://nexus.ethosengine.com/repository/cargo-internal"
CRATES=("rakia-core" "rakia-brit")

# Both crates inherit the version from the workspace ([workspace.package]).
VERSION="$(grep -m1 '^version = ' "${REPO_ROOT}/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/')"
[ -n "${VERSION}" ] || { echo "ERROR: could not parse workspace version from ${REPO_ROOT}/Cargo.toml" >&2; exit 1; }
echo "rakia target version: ${VERSION}"

# Cargo sparse-index path rules, by crate-name length.
sparse_path() {
  local n="$1"
  case "${#n}" in
    1) echo "1/${n}" ;;
    2) echo "2/${n}" ;;
    3) echo "3/${n:0:1}/${n}" ;;
    *) echo "${n:0:2}/${n:2:2}/${n}" ;;
  esac
}

# Native crates: clear the WASM getrandom flag and any sccache wrapper, and
# force the plain token credential provider.
export RUSTFLAGS=""
export RUSTC_WRAPPER=""
export CARGO_REGISTRY_GLOBAL_CREDENTIAL_PROVIDERS="cargo:token"

cd "${REPO_ROOT}"

for crate in "${CRATES[@]}"; do
  index_url="${INDEX_BASE}/$(sparse_path "${crate}")"
  if curl -fsSL "${index_url}" 2>/dev/null | grep -q "\"vers\":\"${VERSION}\""; then
    echo "${crate} ${VERSION} already on the index — nothing to publish."
    continue
  fi

  if [ -z "${CARGO_REGISTRIES_ELOHIM_TOKEN:-}" ]; then
    echo "ERROR: no cargo registry credential — set NEXUS_NPM_TOKEN" >&2
    echo "       (or CARGO_REGISTRIES_ELOHIM_TOKEN directly)." >&2
    exit 1
  fi

  echo "Publishing ${crate} ${VERSION} to the elohim registry…"
  set +e
  OUT="$(cargo publish -p "${crate}" --registry elohim 2>&1)"
  RC=$?
  set -e
  echo "${OUT}"

  if [ ${RC} -ne 0 ]; then
    # Lost a race or rebuilt the same version — treat "already published" as success.
    if echo "${OUT}" | grep -qiE 'already (exists|uploaded)|409|conflict'; then
      echo "${crate} ${VERSION} already present (409) — treating as success."
      continue
    fi
    exit ${RC}
  fi
  echo "Published ${crate} ${VERSION}."
done

echo "rakia publish stage complete."
