# Fish completion for anthill-tasks.

function __anthill_tasks_names
    set -l file tasks.toml
    set -l words (commandline -opc)
    for index in (seq (count $words))
        switch $words[$index]
            case -f --file
                set -l next (math $index + 1)
                if test $next -le (count $words)
                    set file $words[$next]
                end
            case '--file=*'
                set file (string replace -- --file= '' $words[$index])
        end
    end
    anthill-tasks --list --file $file 2>/dev/null | string replace -r '^(\S+) +' '$1\t'
end

complete -c anthill-tasks -f -a '(__anthill_tasks_names)'
complete -c anthill-tasks -s f -l file -r -F -d 'Tasks file'
complete -c anthill-tasks -s j -l jobs -x -d 'Tasks to run at the same time'
complete -c anthill-tasks -l set -x -d 'Give a variable another value'
complete -c anthill-tasks -s n -l dry-run -d 'Explain what would run and why'
complete -c anthill-tasks -s w -l watch -d 'Run again whenever an input changes'
complete -c anthill-tasks -s k -l keep-going -d 'Continue with independent tasks after a failure'
complete -c anthill-tasks -s l -l list -d 'Show the tasks'
complete -c anthill-tasks -l graph -x -a 'mermaid dot' -d 'Show the dependencies as a diagram'
complete -c anthill-tasks -l force -d 'Run even if unchanged'
complete -c anthill-tasks -l no-cache -d 'Read every file again'
complete -c anthill-tasks -l timings -d 'Show durations and the slowest chain'
complete -c anthill-tasks -l json -d 'Print one JSON object per event'
complete -c anthill-tasks -l no-progress -d 'Do not show running tasks'
complete -c anthill-tasks -l init -d 'Write a sample tasks file'
complete -c anthill-tasks -l completions -x -a 'bash zsh fish' -d 'Show a completion script'
complete -c anthill-tasks -s h -l help -d 'Show the help'
complete -c anthill-tasks -s V -l version -d 'Show the version'
