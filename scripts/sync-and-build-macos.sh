#!/usr/bin/env bash
# Build, install, and sync the macOS native project tabs fork of Winc.
#
# Subcommands:
#   build                             Compile release binaries and bundle target/release/bundle/winc.app
#   install [--no-build] [--force-quit]
#                                     Build (unless --no-build), back up existing /Applications/winc.app
#                                     to /tmp/winc.app.backup.<timestamp>, and replace /Applications/winc.app
#   sync [--install] [--force-quit]   Fetch upstream, fast-forward main, rebase feat/macos-project-tabs,
#                                     run fmt/clippy/tests, build winc.app, and optionally install
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
UPSTREAM_REMOTE="${UPSTREAM_REMOTE:-upstream}"
MAIN_BRANCH="${MAIN_BRANCH:-main}"
FORK_BRANCH="${FORK_BRANCH:-feat/macos-project-tabs}"
BUNDLE_APP="$REPO_ROOT/target/release/bundle/winc.app"
INSTALL_DEST="/Applications/winc.app"

log() {
  printf '[winc-macos-tabs] %s\n' "$*"
}

warn() {
  printf '[winc-macos-tabs] warning: %s\n' "$*" >&2
}

die() {
  printf '[winc-macos-tabs] error: %s\n' "$*" >&2
  exit 1
}

usage() {
  cat <<EOF
Usage: $(basename "$0") <subcommand> [options]

Subcommands:
  build
      Compile release binaries and package ${BUNDLE_APP}.

  install [--no-build] [--force-quit]
      Build winc.app (unless --no-build is passed), back up any existing
      ${INSTALL_DEST} to /tmp/winc.app.backup.<timestamp>, and install the new bundle.

  sync [--install] [--force-quit]
      1. git fetch ${UPSTREAM_REMOTE}
      2. Fast-forward local ${MAIN_BRANCH} to ${UPSTREAM_REMOTE}/${MAIN_BRANCH}
      3. Rebase ${FORK_BRANCH} onto ${MAIN_BRANCH} (stops cleanly on conflict)
      4. Run cargo fmt --all --check, cargo clippy --workspace --all-targets -- -D warnings,
         and cargo test -p winc-config
      5. Run build (and install if --install is passed)

Options:
  --install      With 'sync', also back up and replace ${INSTALL_DEST} after building.
  --no-build     With 'install', reuse an existing ${BUNDLE_APP}.
  --force-quit   When Winc is running during 'install', request graceful quit without prompting.
  -h, --help     Show this help message.
EOF
}

require_macos() {
  [[ "$(uname -s)" == "Darwin" ]] || die "this script only supports macOS"
}

require_cargo() {
  if ! command -v cargo >/dev/null 2>&1; then
    die "cargo not found (checked \$HOME/.cargo/bin and PATH); install Rust via https://rustup.rs first"
  fi
}

read_version() {
  tr -d '[:space:]' < "$REPO_ROOT/VERSION"
}

run_build() {
  require_macos
  require_cargo

  cd "$REPO_ROOT"
  local version arch
  version="$(read_version)"
  log "Building Winc ${version} (macOS native project tabs fork)..."

  # Explicitly keep official Sparkle update feeds disabled for local fork builds.
  unset WINC_UPDATE_CHANNELS WINC_UPDATE_PUBLIC_KEY WINC_UPDATE_PRIVATE_KEY

  cargo xtask app

  [[ -d "$BUNDLE_APP" ]] || die "expected bundle not found at ${BUNDLE_APP}"
  if ! codesign --verify --deep --strict "$BUNDLE_APP" >/dev/null 2>&1; then
    log "Applying ad-hoc signature to ${BUNDLE_APP}..."
    codesign --force --deep --sign - "$BUNDLE_APP"
    codesign --verify --deep --strict "$BUNDLE_APP"
  fi

  arch="$(lipo -archs "$BUNDLE_APP/Contents/MacOS/winc" 2>/dev/null || uname -m)"
  log "Build complete: Winc ${version} (${arch})"
  log "Bundle path: ${BUNDLE_APP}"
}

ensure_winc_not_running() {
  local force_quit="$1"
  if ! pgrep -x winc >/dev/null 2>&1; then
    return 0
  fi

  warn "Winc is currently running."
  if [[ "$force_quit" != "true" ]]; then
    if [[ -t 0 ]]; then
      local reply=""
      printf '[winc-macos-tabs] Request Winc to quit cleanly before replacing %s? [y/N] ' "$INSTALL_DEST"
      read -r reply
      case "$reply" in
        y|Y|yes|YES) ;;
        *) die "aborted because Winc is still running; quit Winc first and re-run" ;;
      esac
    else
      die "Winc is running in a non-interactive shell; quit Winc first or pass --force-quit"
    fi
  fi

  log "Requesting Winc to quit gracefully..."
  osascript -e 'tell application "Winc" to quit' >/dev/null 2>&1 || true

  local i
  for i in 1 2 3 4 5 6 7 8 9 10; do
    if ! pgrep -x winc >/dev/null 2>&1; then
      return 0
    fi
    sleep 0.5
  done

  die "Winc is still running (possibly waiting on unsaved files); quit it manually and re-run"
}

run_install() {
  local no_build="$1"
  local force_quit="$2"

  require_macos
  if [[ "$no_build" != "true" ]]; then
    run_build
  else
    [[ -d "$BUNDLE_APP" ]] || die "--no-build specified, but ${BUNDLE_APP} does not exist"
  fi

  ensure_winc_not_running "$force_quit"

  local version timestamp backup_path staging_path
  version="$(read_version)"
  timestamp="$(date '+%Y%m%d-%H%M%S')"
  backup_path="/tmp/winc.app.backup.${timestamp}"
  staging_path="/Applications/.winc.app.staging.$$"

  if [[ -d "$INSTALL_DEST" ]]; then
    log "Backing up existing ${INSTALL_DEST} to ${backup_path}..."
    ditto "$INSTALL_DEST" "$backup_path"
    [[ -d "$backup_path" ]] || die "failed to create backup at ${backup_path}"
  else
    backup_path=""
  fi

  rm -rf "$staging_path"
  log "Staging new bundle to ${staging_path}..."
  if ! ditto "$BUNDLE_APP" "$staging_path"; then
    rm -rf "$staging_path"
    die "failed to stage bundle into /Applications (check write permissions)"
  fi

  log "Replacing ${INSTALL_DEST}..."
  if [[ -e "$INSTALL_DEST" ]]; then
    if ! rm -rf "$INSTALL_DEST"; then
      rm -rf "$staging_path"
      die "failed to remove existing ${INSTALL_DEST}"
    fi
  fi

  if ! mv "$staging_path" "$INSTALL_DEST"; then
    rm -rf "$staging_path"
    if [[ -n "$backup_path" && -d "$backup_path" ]]; then
      warn "Install failed; restoring backup from ${backup_path}..."
      ditto "$backup_path" "$INSTALL_DEST" || true
    fi
    die "failed to move staged bundle to ${INSTALL_DEST}"
  fi

  codesign --verify --deep --strict "$INSTALL_DEST"
  log "Installed Winc ${version} to ${INSTALL_DEST}"
  if [[ -n "$backup_path" ]]; then
    log "Backup saved at: ${backup_path}"
    log "Rollback command: rm -rf ${INSTALL_DEST} && ditto ${backup_path} ${INSTALL_DEST}"
  fi
}

run_sync() {
  local do_install="$1"
  local force_quit="$2"

  require_macos
  require_cargo
  cd "$REPO_ROOT"

  if [[ -n "$(git status --porcelain)" ]]; then
    die "working tree is dirty; commit or stash changes before running sync"
  fi

  if ! git remote get-url "$UPSTREAM_REMOTE" >/dev/null 2>&1; then
    die "remote '${UPSTREAM_REMOTE}' is not configured; run: git remote add ${UPSTREAM_REMOTE} https://github.com/DEEIX-AI/Winc.git"
  fi

  if ! git show-ref --verify --quiet "refs/heads/${FORK_BRANCH}"; then
    die "local fork branch '${FORK_BRANCH}' does not exist"
  fi

  log "Fetching ${UPSTREAM_REMOTE}..."
  git fetch "$UPSTREAM_REMOTE" --tags

  log "Fast-forwarding ${MAIN_BRANCH} to ${UPSTREAM_REMOTE}/${MAIN_BRANCH}..."
  if git show-ref --verify --quiet "refs/heads/${MAIN_BRANCH}"; then
    git checkout "$MAIN_BRANCH"
    git merge --ff-only "${UPSTREAM_REMOTE}/${MAIN_BRANCH}"
  else
    git checkout -b "$MAIN_BRANCH" "${UPSTREAM_REMOTE}/${MAIN_BRANCH}"
  fi

  log "Rebasing ${FORK_BRANCH} onto ${MAIN_BRANCH}..."
  git checkout "$FORK_BRANCH"
  if ! git rebase "$MAIN_BRANCH"; then
    warn "Rebase conflict encountered while rebasing ${FORK_BRANCH} onto ${MAIN_BRANCH}."
    warn "Resolve conflicts, then run 'git rebase --continue' (or 'git rebase --abort' to cancel)."
    exit 1
  fi

  log "Running cargo fmt --all --check..."
  cargo fmt --all --check

  log "Running cargo clippy --workspace --all-targets -- -D warnings..."
  cargo clippy --workspace --all-targets -- -D warnings

  log "Running cargo test -p winc-config..."
  cargo test -p winc-config

  if [[ "$do_install" == "true" ]]; then
    run_install "false" "$force_quit"
  else
    run_build
  fi

  local version
  version="$(read_version)"
  log "Sync complete (upstream base VERSION = ${version})."
  log "To publish to your fork and trigger a GitHub Release:"
  log "  git push --force-with-lease origin ${FORK_BRANCH}"
  log "  git tag tabs-v${version} && git push origin tabs-v${version}"
}

main() {
  if (($# == 0)); then
    usage
    exit 2
  fi

  local cmd="$1"
  shift

  case "$cmd" in
    -h|--help|help)
      usage
      ;;
    build)
      (($# == 0)) || die "unexpected argument(s) for build: $*"
      run_build
      ;;
    install)
      local no_build=false
      local force_quit=false
      while (($# > 0)); do
        case "$1" in
          --no-build) no_build=true ;;
          --force-quit) force_quit=true ;;
          -h|--help) usage; exit 0 ;;
          *) die "unknown option for install: $1" ;;
        esac
        shift
      done
      run_install "$no_build" "$force_quit"
      ;;
    sync)
      local do_install=false
      local force_quit=false
      while (($# > 0)); do
        case "$1" in
          --install) do_install=true ;;
          --force-quit) force_quit=true ;;
          -h|--help) usage; exit 0 ;;
          *) die "unknown option for sync: $1" ;;
        esac
        shift
      done
      run_sync "$do_install" "$force_quit"
      ;;
    *)
      die "unknown subcommand '${cmd}' (expected: build, install, or sync)"
      ;;
  esac
}

main "$@"
