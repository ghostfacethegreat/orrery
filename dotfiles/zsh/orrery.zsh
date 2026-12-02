# Orrery zsh integration. Modular, guarded, and fast.
# Personal overrides: ~/.config/orrery/overrides.zsh (never managed).
export PATH="$HOME/.local/bin:$PATH"

# Discover Homebrew without requiring a separate Oh My Zsh framework.
if [[ -z "${HOMEBREW_PREFIX:-}" ]]; then
  if [[ -x /opt/homebrew/bin/brew ]]; then
    export HOMEBREW_PREFIX="/opt/homebrew"
  elif [[ -x /usr/local/bin/brew ]]; then
    export HOMEBREW_PREFIX="/usr/local"
  fi
fi
# Rustup may be installed as a Homebrew keg-only formula; its toolchain shims live in ~/.cargo/bin.
export PATH="$HOME/.cargo/bin:$PATH"
if [[ -n "${HOMEBREW_PREFIX:-}" ]]; then
  export PATH="$HOMEBREW_PREFIX/opt/rustup/bin:$HOMEBREW_PREFIX/bin:$HOMEBREW_PREFIX/sbin:$PATH"
fi

# History and completion.
HISTFILE="${HISTFILE:-$HOME/.zsh_history}"
HISTSIZE=50000
SAVEHIST=50000
setopt AUTO_CD EXTENDED_HISTORY HIST_IGNORE_ALL_DUPS HIST_IGNORE_SPACE SHARE_HISTORY
unsetopt BEEP
autoload -Uz compinit
compinit -C
zstyle ':completion:*' menu select
zstyle ':completion:*' matcher-list 'm:{a-zA-Z}={A-Za-z}'

if command -v starship >/dev/null 2>&1; then eval "$(starship init zsh)"; fi
if command -v zoxide >/dev/null 2>&1; then eval "$(zoxide init zsh)"; fi
if command -v mise >/dev/null 2>&1; then eval "$(mise activate zsh)"; fi

# fzf: Ctrl-T file picker and Alt-C directory picker.
export FZF_DEFAULT_OPTS="${FZF_DEFAULT_OPTS:-} --height=70% --layout=reverse --border --info=inline --prompt='› ' --pointer='▌' --color=fg:#c9c4d4,fg+:#f5f3ff,bg:#16151c,bg+:#282533,hl:#a78bfa,hl+:#c4b5fd,prompt:#a78bfa,pointer:#c4b5fd,marker:#86efac,border:#484454"
if command -v fd >/dev/null 2>&1; then
  export FZF_DEFAULT_COMMAND='fd --type f --hidden --follow --exclude .git'
  export FZF_ALT_C_COMMAND='fd --type d --hidden --follow --exclude .git'
fi
if command -v fzf >/dev/null 2>&1; then
  if [[ -n "${HOMEBREW_PREFIX:-}" && -r "$HOMEBREW_PREFIX/opt/fzf/shell/key-bindings.zsh" ]]; then
    source "$HOMEBREW_PREFIX/opt/fzf/shell/key-bindings.zsh"
    [[ -r "$HOMEBREW_PREFIX/opt/fzf/shell/completion.zsh" ]] && source "$HOMEBREW_PREFIX/opt/fzf/shell/completion.zsh"
  elif [[ -r "$HOME/.fzf.zsh" ]]; then
    source "$HOME/.fzf.zsh"
  fi
fi
if command -v atuin >/dev/null 2>&1; then eval "$(atuin init zsh --disable-up-arrow)"; fi

# Useful, guarded aliases.
if command -v eza >/dev/null 2>&1; then
  alias ls='eza --icons=auto --group-directories-first'
  alias ll='eza -lah --icons=auto --group-directories-first'
  alias la='eza -a --icons=auto'
  alias lt='eza --tree --level=2 --icons=auto'
fi
if command -v bat >/dev/null 2>&1; then alias catp='bat --paging=never'; fi
if command -v nvim >/dev/null 2>&1; then alias v='nvim'; fi
if command -v lazygit >/dev/null 2>&1; then alias lg='lazygit'; fi
if command -v git >/dev/null 2>&1; then
  alias gs='git status --short --branch'
  alias gl='git log --graph --decorate --oneline -20'
  alias gd='git diff'
fi
alias c='clear'
alias ..='cd ..'
alias ...='cd ../..'
mkcd() { [[ -n "$1" ]] || return 2; mkdir -p -- "$1" && cd -- "$1"; }

# Pick a saved tmux session by name.
if command -v sesh >/dev/null 2>&1 && command -v jq >/dev/null 2>&1 && command -v fzf >/dev/null 2>&1; then
  s() {
    local selected
    selected="$(sesh list --json 2>/dev/null | jq -r '.[].name' | fzf)"
    [[ -n "$selected" ]] && sesh connect "$selected"
  }
fi

alias o='orrery'
alias od='orrery doctor'
alias oi='orrery install'
alias oa='orrery apps'
alias op='orrery projects'
alias oo='orrery open'
alias oconfig='orrery config --show'
alias octl='orrery'
alias miyori='orrery open miyori-ai'
alias t='tmux'
alias ta='tmux attach -t'
alias tn='tmux new-session -s'

bindkey -v
bindkey '^P' up-history
bindkey '^N' down-history
bindkey '^?' backward-delete-char
bindkey '^w' backward-kill-word
bindkey '\e[3~' delete-char

# Suggestions, personal overrides, then syntax highlighting (must be last).
if [[ -n "${HOMEBREW_PREFIX:-}" ]]; then
  [[ -r "$HOMEBREW_PREFIX/share/zsh-autosuggestions/zsh-autosuggestions.zsh" ]] && source "$HOMEBREW_PREFIX/share/zsh-autosuggestions/zsh-autosuggestions.zsh"
fi
[[ -f "$HOME/.config/orrery/overrides.zsh" ]] && source "$HOME/.config/orrery/overrides.zsh"
if [[ -n "${HOMEBREW_PREFIX:-}" ]]; then
  [[ -r "$HOMEBREW_PREFIX/share/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh" ]] && source "$HOMEBREW_PREFIX/share/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh"
fi

if [[ -t 1 && "${ORRERY_WELCOME:-1}" = "1" ]]; then
  printf '\033[38;2;139;124;246m◆\033[0m \033[38;2;196;181;253mOrrery\033[0m · \033[38;2;107;104;128mtype "orrery" for commands\033[0m\n'
fi
