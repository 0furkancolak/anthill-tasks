#compdef anthill-tasks
# Zsh completion for anthill-tasks.

_anthill_tasks_names() {
    local -a list descriptions names
    local file=${opt_args[-f]:-${opt_args[--file]:-tasks.toml}}
    list=(${(f)"$(anthill-tasks --list --file ${(Q)file} 2>/dev/null)"})
    names=(${list%% *})
    descriptions=($list)
    compadd -l -d descriptions -a names
}

_anthill_tasks() {
    _arguments -s -S \
        '(-f --file)'{-f+,--file=}'[tasks file]:file:_files' \
        '(-j --jobs)'{-j+,--jobs=}'[tasks to run at the same time]:number:' \
        '*--set=[give a variable another value]:NAME=VALUE:' \
        '(-n --dry-run)'{-n,--dry-run}'[explain what would run and why]' \
        '(-w --watch)'{-w,--watch}'[run again whenever an input changes]' \
        '(-k --keep-going)'{-k,--keep-going}'[continue with independent tasks after a failure]' \
        '(-l --list)'{-l,--list}'[show the tasks]' \
        '--graph=[show the dependencies as a diagram]:format:(mermaid dot)' \
        '--force[run even if unchanged]' \
        '--no-cache[read every file again]' \
        '--timings[show durations and the slowest chain]' \
        '--json[print one JSON object per event]' \
        '--no-progress[do not show running tasks]' \
        '--init[write a sample tasks file]' \
        '--completions=[show a completion script]:shell:(bash zsh fish)' \
        '(-h --help)'{-h,--help}'[show the help]' \
        '(-V --version)'{-V,--version}'[show the version]' \
        '*:task:_anthill_tasks_names'
}

if [[ $funcstack[1] == _anthill-tasks ]]; then
    _anthill_tasks "$@"
else
    compdef _anthill_tasks anthill-tasks
fi
