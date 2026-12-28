# For interactive terminals only: scripts must not mistake this system for another one.
case $- in *i*)
  command -v neofetch >/dev/null 2>&1 || alias neofetch=fastfetch
  alias sudo='sudo '   # makes the names below work after sudo too
  for pm in apt apt-get pacman zypper; do command -v $pm >/dev/null 2>&1 || alias $pm="/usr/lib/blackbox/other-pm $pm"; done; unset pm
  command_not_found_handle() { /usr/lib/blackbox/not-found "$@"; }; command_not_found_handler() { /usr/lib/blackbox/not-found "$@"; }
  if [ -n "${BASH_VERSION:-}" ]; then . /usr/share/bash-completion/completions/bpm; fi
  if [ "$(id -u)" != 0 ] && [ -n "$HOME" ] && [ ! -e "$HOME/.local/state/blackbox/terminal-hint" ]; then
    mkdir -p "$HOME/.local/state/blackbox" 2>/dev/null && : > "$HOME/.local/state/blackbox/terminal-hint" 2>/dev/null
    printf '\033[1mBlackBox OS\033[0m uses its own package manager, bpm:\n  bpm search <text>          find programs\n  sudo bpm install <name>    install\n  sudo bpm upgrade           update everything\n\n'
  fi;;
esac
