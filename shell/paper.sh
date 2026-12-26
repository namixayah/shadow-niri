# shdntw//sakura — shell formatting (template for ~/.config/shdntw/shell.sh, written by shadow-theme;
# ~/.bashrc and ~/.zshrc source it). Only the 16 terminal colours are used, so whatever kitty maps them to
# (Paper day or night) is what you see: folders in ink, links and programs in pencil tones, the seal red
# only for what needs a look (broken links, errors, matches).

# ls / eza / tree: directories bold ink, links blue-grey, programs green, archives gold, broken links red
export LS_COLORS="di=1;39:ln=34:so=35:pi=33:ex=32:bd=33;1:cd=33;1:su=30;41:sg=30;43:tw=1;39:ow=1;39:or=31;4:mi=31;4:*.tar=33:*.gz=33:*.zst=33:*.xz=33:*.zip=33:*.7z=33:*.rar=33:*.deb=33:*.rpm=33:*.pkg.tar.zst=33:*.png=35:*.jpg=35:*.jpeg=35:*.webp=35:*.svg=35:*.gif=35:*.mp4=35:*.mkv=35:*.webm=35:*.mp3=36:*.flac=36:*.ogg=36:*.wav=36:*.pdf=34:*.md=39:*.txt=39"
export EZA_COLORS="da=90:uu=90:gu=90:sn=90:sb=90:ur=90:uw=90:ux=32:gr=90:gw=90:gx=32:tr=90:tw=90:tx=32"
# grep: the match in seal red, file names in pencil, line numbers faint
export GREP_COLORS="ms=1;31:mc=1;31:sl=:cx=:fn=90:ln=90:bn=90:se=90"
# less / man: headings bold ink, underlined words in the seal, the status line reversed
export LESS="-R --use-color -Dd+r\$Du+b -DP+k -DS+ky"
export LESS_TERMCAP_md=$'\e[1;39m' LESS_TERMCAP_me=$'\e[0m'
export LESS_TERMCAP_us=$'\e[4;31m' LESS_TERMCAP_ue=$'\e[0m'
export LESS_TERMCAP_so=$'\e[7m'    LESS_TERMCAP_se=$'\e[0m'
export MANROFFOPT="-c"
# bat / delta: their "ansi" theme follows the terminal's colours, so they turn day / night with the rest
export BAT_THEME=ansi
export DELTA_FEATURES="+side-by-side"
# fzf: no box, a hairline, the seal for the pointer and the matched letters
export FZF_DEFAULT_OPTS="--color=bg+:-1,bg:-1,fg:-1,fg+:-1:bold,hl:1,hl+:1,info:8,border:8,prompt:1,pointer:1,marker:1,spinner:8,header:8 --pointer=› --marker=● --prompt='› ' --border=none --info=inline-right --layout=reverse --height=40%"
# colour for the everyday tools
alias ls='ls --color=auto --group-directories-first' grep='grep --color=auto' diff='diff --color=auto' ip='ip -color=auto'
