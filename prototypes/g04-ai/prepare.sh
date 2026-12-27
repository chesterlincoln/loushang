#!/bin/sh
set -eu
base=37c924ea3be14f2089d755c61c3068648b6f8167
d=$(mktemp -d "${TMPDIR:?}/probe.XXXXXXXX")
echo "$d"
git archive "$base" Cargo.toml Cargo.lock data/lab.json data/models.json src/ai tests/observe.rs >"$d/input.tar"
tar xf "$d/input.tar" -C "$d"
mkdir -p "$d/sdk/src" "$d/sdk/data" "$d/examples"
mv "$d/src/ai" "$d/sdk/src/"
mv "$d/data/models.json" "$d/sdk/data/"
echo 'pub mod ai;' > "$d/sdk/src/lib.rs"
awk '
/^\[dependencies\]/ {deps=1; print; next}
/^\[/ && deps {exit}
!deps {print}
deps && /^(serde|serde_json|url|async-trait|jsonschema|tokio|tokio-util|uuid|base64|reqwest) =/ {
  if ($1=="tokio") gsub(/, "(signal|process)"/,"")
  print
}' "$d/Cargo.toml" > "$d/sdk/Cargo.toml"
cat > "$d/Cargo.toml" <<'EOF'
[package]
name="monitor-client"
edition="2024"
version="0.0.0"
[dependencies]
loushang={path="sdk"}
serde_json="1"
async-trait="0.1"
tokio={version="1",features=["macros","rt","sync","time","test-util"]}
EOF
