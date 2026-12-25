# Bash completion for anthill-tasks. Works with the bash 3.2 of macOS.

_anthill_tasks_names() {
    # The tasks of the file that is named on the command line, or of tasks.toml.
    local file=tasks.toml index
    for ((index = 1; index < COMP_CWORD; index++)); do
        case ${COMP_WORDS[index]} in
            -f | --file)
                file=${COMP_WORDS[index + 1]}
                [[ $file == = ]] && file=${COMP_WORDS[index + 2]}
                ;;
            # Bash 3.2 does not split words at '='.
            --file=?*) file=${COMP_WORDS[index]#*=} ;;
        esac
    done
    anthill-tasks --list --file "$file" 2>/dev/null | cut -d ' ' -f 1
}

_anthill_tasks() {
    local before current previous candidate candidates prefix
    # Bash splits words at ':', which is part of the names of included tasks.
    before=${COMP_LINE:0:COMP_POINT}
    current=${before##*[[:space:]]}
    previous=${COMP_WORDS[COMP_CWORD - 1]}
    COMPREPLY=()
    case $previous in
        -f | --file)
            while IFS= read -r candidate; do
                COMPREPLY+=("$candidate")
            done < <(compgen -f -- "${COMP_WORDS[COMP_CWORD]}")
            return
            ;;
        -j | --jobs | --set) return ;;
        --graph) candidates=$'mermaid\ndot' ;;
        --completions) candidates=$'bash\nzsh\nfish' ;;
        *)
            case $current in
                -*) candidates=$(printf '%s\n' --file --jobs --set --dry-run --watch --keep-going \
                    --list --graph --force --no-cache --timings --json --no-progress --init \
                    --completions --help --version) ;;
                *) candidates=$(_anthill_tasks_names) ;;
            esac
            ;;
    esac
    # Bash replaces only the part after the last ':'.
    prefix=
    [[ $current == *:* && $COMP_WORDBREAKS == *:* ]] && prefix=${current%"${current##*:}"}
    while IFS= read -r candidate; do
        if [[ -n $candidate && $candidate == "$current"* ]]; then
            COMPREPLY+=("${candidate#"$prefix"}")
        fi
    done <<<"$candidates"
}

complete -o filenames -F _anthill_tasks anthill-tasks
