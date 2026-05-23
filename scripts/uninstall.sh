#!/usr/bin/env bash
# wikigraph uninstaller
set -euo pipefail

BINARY_NAME="wikigraph"
SKILL_NAME="wikigraph"

WIKIGRAPH_INSTALL_DIR="${WIKIGRAPH_INSTALL_DIR:-$HOME/.local/bin}"
WIKIGRAPH_YES="${WIKIGRAPH_YES:-0}"
REMOVE_SKILL="${WIKIGRAPH_REMOVE_SKILL:-0}"

INPUT_FD=""
C_RESET=""; C_DIM=""; C_RED=""; C_GREEN=""; C_YELLOW=""; C_BOLD=""

die()      { printf '%s✗ %s%s\n' "$C_RED" "$*" "$C_RESET" >&2; exit 1; }
log_info() { printf '%s  %s%s\n' "$C_DIM" "$*" "$C_RESET" >&2; }
log_warn() { printf '%s!  %s%s\n' "$C_YELLOW" "$*" "$C_RESET" >&2; }
log_ok()   { printf '%s✓  %s%s\n' "$C_GREEN" "$*" "$C_RESET" >&2; }

init_colors() {
    if [ -t 1 ] && [ -z "${NO_COLOR:-}" ] && [ "${TERM:-}" != "dumb" ]; then
        C_RESET=$'\033[0m'; C_DIM=$'\033[2m'; C_RED=$'\033[31m'
        C_GREEN=$'\033[32m'; C_YELLOW=$'\033[33m'; C_BOLD=$'\033[1m'
    fi
}

detect_tty() {
    if [ "$WIKIGRAPH_YES" = "1" ]; then INPUT_FD=""; return 1; fi
    if [ -t 0 ]; then INPUT_FD="0"; return 0; fi
    if [ -e /dev/tty ] && [ -r /dev/tty ]; then INPUT_FD="/dev/tty"; return 0; fi
    INPUT_FD=""; return 1
}

read_line() {
    local answer
    if [ "$INPUT_FD" = "0" ]; then IFS= read -r answer || answer=""
    else IFS= read -r answer < /dev/tty || answer=""
    fi
    printf '%s' "$answer"
}

prompt_yesno() {
    local question="$1" default="$2" answer
    if [ -z "$INPUT_FD" ]; then
        [ "$default" = "Y" ] && return 0 || return 1
    fi
    local hint; [ "$default" = "Y" ] && hint="[Y/n]" || hint="[y/N]"
    printf '%s%s%s %s ' "$C_BOLD" "$question" "$C_RESET" "$hint" >&2
    answer="$(read_line)"
    answer="${answer:-$default}"
    case "$answer" in [Yy]*) return 0 ;; *) return 1 ;; esac
}

print_usage() {
    cat <<'USAGE'
wikigraph uninstaller

Usage:
  ./scripts/uninstall.sh [flags]

Flags:
  --install-dir PATH    Where binary was installed (default: $HOME/.local/bin)
  --remove-skill        Remove user-level skill too
  --yes, -y             Accept all defaults non-interactively
  --help, -h            Show this message

Environment:
  WIKIGRAPH_INSTALL_DIR, WIKIGRAPH_REMOVE_SKILL, WIKIGRAPH_YES, NO_COLOR
USAGE
}

parse_args() {
    while [ $# -gt 0 ]; do
        case "$1" in
            --install-dir)   WIKIGRAPH_INSTALL_DIR="$2"; shift 2 ;;
            --remove-skill)  REMOVE_SKILL=1; shift ;;
            --yes|-y)        WIKIGRAPH_YES=1; shift ;;
            --help|-h)       print_usage; exit 0 ;;
            *)               die "Unknown flag: $1 (use --help)" ;;
        esac
    done
}

main() {
    init_colors
    parse_args "$@"
    detect_tty || true

    local binary="${WIKIGRAPH_INSTALL_DIR}/${BINARY_NAME}"
    local user_skill="$HOME/.claude/skills/${SKILL_NAME}"

    printf '\n%swikigraph uninstaller%s\n' "$C_BOLD" "$C_RESET"
    printf '  %sbinary%s  %s%s\n' "$C_DIM" "$C_RESET" "$binary" \
        "$([ -f "$binary" ] && echo "" || echo " (not present)")"
    printf '  %sskill%s   %s%s\n' "$C_DIM" "$C_RESET" "$user_skill" \
        "$([ -d "$user_skill" ] && echo "" || echo " (not present)")"

    if [ ! -f "$binary" ] && [ ! -d "$user_skill" ]; then
        log_info "Nothing to uninstall"
        exit 0
    fi

    if [ -f "$binary" ]; then
        if prompt_yesno "Remove binary $binary?" "Y"; then
            rm -f "$binary"
            log_ok "Removed $binary"
            local dir; dir="$(dirname "$binary")"
            [ -d "$dir" ] && [ -z "$(ls -A "$dir" 2>/dev/null)" ] && rmdir "$dir" 2>/dev/null && \
                log_info "Removed empty $dir"
        else
            log_info "Kept $binary"
        fi
    fi

    if [ -d "$user_skill" ]; then
        local should_remove=0
        if [ "$REMOVE_SKILL" = "1" ]; then
            should_remove=1
        elif prompt_yesno "Remove user skill $user_skill?" "N"; then
            should_remove=1
        fi
        if [ "$should_remove" = "1" ]; then
            local backup="${user_skill}.backup_$(date +%Y%m%d_%H%M%S)_$$"
            cp -r "$user_skill" "$backup"
            log_info "Backup: $backup"
            rm -rf "$user_skill"
            log_ok "Removed $user_skill"
            local parent; parent="$(dirname "$user_skill")"
            [ -d "$parent" ] && [ -z "$(ls -A "$parent" 2>/dev/null)" ] && rmdir "$parent" 2>/dev/null
        else
            log_info "Kept $user_skill"
        fi
    fi

    printf '\n%s✅ Uninstall complete%s\n' "$C_GREEN$C_BOLD" "$C_RESET"
    log_info "Project-level skills (./.claude/skills/${SKILL_NAME}) are not touched — remove manually if needed."
}

main "$@"
