#!/usr/bin/env bash
# Runs a REAL coding model repeatedly in a disposable checkout.
# No automatic publication, model fallback, secret installation or paid provisioning.
set -euo pipefail
root=$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)
: "${MIRA_AGENT_MODEL:?Set an explicitly authorized OpenCode model, e.g. provider/model}"
: "${MIRA_AGENT_OUTPUT:?Set an absolute path outside the repo for candidate artifacts}"
[[ "${MIRA_AGENT_OUTPUT}" = /* ]] || { echo "Output must be absolute"; exit 2; }
rounds=${MIRA_AGENT_ROUNDS:-4}
seconds=${MIRA_AGENT_TIMEOUT:-1200}
[[ "$rounds" =~ ^[1-9][0-9]?$ && "$seconds" =~ ^[1-9][0-9]{0,3}$ ]] || exit 2
(( rounds<=12 && seconds<=3600 )) || exit 2
command -v opencode >/dev/null
command -v timeout >/dev/null
command -v python3 >/dev/null
mkdir -p "$MIRA_AGENT_OUTPUT"
out=$(realpath "$MIRA_AGENT_OUTPUT")
[[ "$out" != "$root" && "$out" != "$root/"* ]] || { echo "Output must be outside repository"; exit 2; }
# A fresh output directory prevents overwriting previously reviewed evidence.
run=$(mktemp -d "$out/mira-agent.XXXXXXXX")
base=$(git -C "$root" rev-parse HEAD)
printf '%s\n' "$base" > "$run/base.txt"
printf '%s\n' "$MIRA_AGENT_MODEL" > "$run/model.txt"
opencode --version > "$run/opencode-version.txt"
git clone --quiet --no-local --no-checkout "$root" "$run/work"
git -C "$run/work" checkout --quiet --detach "$base"
git -C "$run/work" remote remove origin
git -C "$run/work" switch -q -c "mira-agent/$(basename "$run")"
cp "$root/agent/ROUND.md" "$run/round.md"
cd "$run/work"
# Do not expose a GitHub write token, SSH agent or CI credentials to the coding
# process. Use a dedicated isolated host with ONLY the authorized model access.
unset GH_TOKEN GITHUB_TOKEN GITHUB_PAT SSH_AUTH_SOCK SSH_AGENT_PID CIRCLE_TOKEN
export GIT_TERMINAL_PROMPT=0
for ((i=1;i<=rounds;i++)); do
  printf 'Round %s/%s, base %s\n' "$i" "$rounds" "$(git rev-parse HEAD)"
  before=$(git rev-parse HEAD)
  # A fresh session per round reads the prior candidate and progress notes.
  # --auto is intentionally not used. Tool permissions are supplied explicitly.
  export OPENCODE_PERMISSION='{"*":"deny","read":"allow","glob":"allow","grep":"allow","list":"allow","edit":"allow","write":"allow","bash":"deny","external_directory":"deny","webfetch":"deny","websearch":"deny"}'
  if timeout --kill-after=20s "${seconds}s" opencode run --model "$MIRA_AGENT_MODEL" --agent build "$(cat "$run/round.md")" > "$run/round-$i.log" 2>&1; then
    printf '0\n' > "$run/round-$i.status"
  else
    status=$?
    printf '%s\n' "$status" > "$run/round-$i.status"
    echo "Model exited or timed out; preserve candidate for review and stop."
    break
  fi
  # Validate every tracked and untracked path before staging. Reject symlinks,
  # unexpected directories, agent/CI changes and large/binary outputs.
  python3 - <<'PY'
import os, pathlib, subprocess, sys
root=pathlib.Path.cwd()
raw=subprocess.check_output(['git','status','--porcelain=v1','-z','--untracked-files=all','--no-renames'])
entries=[e for e in raw.split(b'\0') if e]
for e in entries:
    p=os.fsdecode(e[3:])
    if not p.startswith(('src/','data/mira/knowledge/','docs/')) or not p.endswith(('.rs','.tsv','.csv','.md','.json','.txt')):
        sys.exit('Unexpected path: '+p)
    file=root/p
    if e[:2].find(b'D')>=0 or file.is_symlink() or not file.is_file() or file.stat().st_size>512_000:
        sys.exit('Unsafe change: '+p)
    if b'\0' in file.read_bytes():
        sys.exit('Binary change: '+p)
PY
  git diff --check
  git add -A -- src data/mira/knowledge docs
  if git diff --cached --quiet; then
    echo "No changes; stopping rather than consuming more model quota."
    break
  fi
  git -c user.name='Mira Agent Candidate' -c user.email='mira-agent@users.noreply.github.com' commit -qm "cognition: agent candidate round $i"
  git diff --binary "$before" HEAD > "$run/round-$i.patch"
  git diff --binary "$base" HEAD > "$run/candidate.patch"
  git format-patch --stdout "$base"..HEAD > "$run/candidate.mbox"
  git rev-parse HEAD > "$run/candidate-head.txt"
done
git status --short > "$run/final-status.txt"
echo "Candidate evidence: $run"
