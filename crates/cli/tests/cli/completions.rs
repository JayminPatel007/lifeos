//! The scripts of `lifeos completions`, in the shells that they are for.

use std::path::Path;
use std::process::Command;

use crate::rig::lifeos;

/// What `shell` prints for `script`, with the `lifeos` under test on its path.
fn in_shell(shell: &str, args: &[&str], script: &str) -> String {
    let folder = Path::new(env!("CARGO_BIN_EXE_lifeos")).parent().unwrap();
    let path = format!("{}:/usr/bin:/bin", folder.display());
    let run = Command::new(shell)
        .args(args)
        .args(["-c", script])
        .env("PATH", path)
        .output()
        .expect("run the shell");
    assert_eq!(String::from_utf8_lossy(&run.stderr), "", "{shell}");
    String::from_utf8(run.stdout).unwrap()
}

#[test]
fn bash_completes_commands_and_flags() {
    let complete = |words: &str, at: usize| {
        let script = format!(
            "eval \"$(lifeos completions bash)\"
             COMP_WORDS=({words}); COMP_CWORD={at}
             _lifeos lifeos \"${{COMP_WORDS[{at}]}}\" \"${{COMP_WORDS[{}]}}\"
             echo \"${{COMPREPLY[*]}}\"",
            at - 1
        );
        in_shell("bash", &["--norc"], &script)
    };

    assert_eq!(complete("lifeos und", 1), "undo\n");
    assert_eq!(complete("lifeos action mo", 2), "move\n");
    assert_eq!(complete("lifeos action move --ba", 3), "--backlog\n");
    assert_eq!(complete("lifeos goal list --status co", 4), "completed\n");
}

#[test]
#[cfg(target_os = "macos")]
fn zsh_takes_the_line_that_the_help_gives() {
    let help = lifeos(&["completions", "--help"]).stdout;
    let line = "eval \"$(lifeos completions zsh)\"";
    assert!(help.contains(line), "{help}");

    let script = format!("autoload -U compinit; compinit -D -u; {line}; echo $_comps[lifeos]");
    assert_eq!(in_shell("zsh", &["-f"], &script), "_lifeos\n");
}

#[test]
fn an_unknown_shell_lists_the_known_ones() {
    let run = lifeos(&["completions", "tcsh", "--json"]);
    assert_eq!(run.exit, 2);
    let message = run.error()["message"].to_string();
    assert!(
        message.contains("bash") && message.contains("zsh"),
        "{message}"
    );
}
