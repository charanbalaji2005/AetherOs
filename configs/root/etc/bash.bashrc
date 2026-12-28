# System-wide settings for interactive bash.
case $- in *i*) ;; *) return;; esac
shopt -s checkwinsize histappend
HISTCONTROL=ignoreboth HISTSIZE=5000
alias ls='ls --color=auto' grep='grep --color=auto' ll='ls -lh'
if [ "$(id -u)" = 0 ]; then PS1='\[\e[1;31m\]\h \w #\[\e[0m\] '; else PS1='\[\e[1;34m\]\u@\h\[\e[0m\] \w \$ '; fi
[ -r /etc/profile.d/blackbox.sh ] && . /etc/profile.d/blackbox.sh
