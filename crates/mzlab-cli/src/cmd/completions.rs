//! `completions bash|zsh|fish`: the shell completion script, generated from the command table, so a command added to the table completes at once.

use std::collections::BTreeSet;

use super::{entries, Entry};
use crate::Outcome;

/// The words that can follow `prefix` (a path of command words) in the table, sorted; hidden commands are left out.
fn next_words(prefix: &[&str]) -> Vec<&'static str> {
    let mut set = BTreeSet::new();
    for e in entries().filter(|e| e.name != "help-md") {
        let w: Vec<&'static str> = e.name.split(' ').collect();
        if w.len() > prefix.len() && w[..prefix.len()] == *prefix {
            set.insert(w[prefix.len()]);
        }
    }
    set.into_iter().collect()
}

/// Every path of command words that has children (the root is the empty path).
fn paths() -> Vec<Vec<&'static str>> {
    let mut set: BTreeSet<Vec<&'static str>> = BTreeSet::new();
    set.insert(Vec::new());
    for e in entries().filter(|e| e.name != "help-md") {
        let w: Vec<&'static str> = e.name.split(' ').collect();
        for k in 1..w.len() {
            set.insert(w[..k].to_vec());
        }
    }
    set.into_iter().collect()
}

/// The options of the command `e`: those of its usage line and of its own help, `--json` where it has it, and `--help`.
fn options(e: &Entry) -> Vec<String> {
    let mut set: BTreeSet<String> = crate::catalog::full::flags(e, &crate::catalog::usage_of(e))
        .into_iter()
        .map(|f| f.name)
        .filter(|n| n.starts_with("--"))
        .collect();
    if super::reads_json(e.name) || super::json_by_default(e.name) {
        set.insert("--json".into());
    }
    set.insert("--help".into());
    set.into_iter().collect()
}

/// Every command with its options.
fn commands() -> impl Iterator<Item = (&'static str, String)> {
    entries()
        .filter(|e| e.name != "help-md")
        .map(|e| (e.name, options(e).join(" ")))
}

/// Every path of command words, groups and commands: the scripts read the words before the cursor up to the first one that is none of these.
fn known() -> BTreeSet<String> {
    let groups = paths().into_iter().map(|p| p.join(" "));
    groups
        .filter(|p| !p.is_empty())
        .chain(commands().map(|(n, _)| n.to_string()))
        .collect()
}

fn bash() -> String {
    let mut s = String::from(
        "# bash completion for mzlab-cli: source this file\n_mzlab_cli() {\n  local cur=\"${COMP_WORDS[COMP_CWORD]}\" path=\"\" more=\"\" words=\"\" i\n  for ((i = 1; i < COMP_CWORD; i++)); do\n    case \"$path ${COMP_WORDS[i]}\" in\n",
    );
    let all: Vec<String> = known().iter().map(|k| format!("\" {k}\"")).collect();
    s += &format!(
        "      {}) path=\"$path ${{COMP_WORDS[i]}}\" ;;\n",
        all.join("|")
    );
    s += "      *) more=1; break ;;\n    esac\n  done\n  if [[ \"$cur\" == -* ]]; then\n    case \"$path\" in\n";
    for (name, opts) in commands() {
        s += &format!("      \" {name}\") words=\"{opts}\" ;;\n");
    }
    s += "    esac\n  elif [[ -z \"$more\" ]]; then\n    case \"$path\" in\n";
    for p in paths() {
        let key = p.iter().map(|w| format!(" {w}")).collect::<String>();
        s += &format!(
            "      \"{key}\") words=\"{}\" ;;\n",
            next_words(&p).join(" ")
        );
    }
    s + "    esac\n  fi\n  COMPREPLY=($(compgen -W \"$words\" -- \"$cur\"))\n}\ncomplete -o default -F _mzlab_cli mzlab-cli\n"
}

/// `path` is a special name in zsh (it is `$PATH`), so the words before the cursor go in `at`. The last lines serve both ways of loading: a file of
/// `$fpath` is run as the completion itself at the first Tab, a sourced one only declares it.
fn zsh() -> String {
    let mut s = String::from(
        "#compdef mzlab-cli\n# zsh completion for mzlab-cli: put this file in a folder of $fpath as _mzlab-cli\n_mzlab_cli() {\n  local at=\"\" more=\"\" i\n  local -a w\n  for ((i = 2; i < CURRENT; i++)); do\n    case \"$at ${words[i]}\" in\n",
    );
    let all: Vec<String> = known().iter().map(|k| format!("\" {k}\"")).collect();
    s += &format!("      {}) at=\"$at ${{words[i]}}\" ;;\n", all.join("|"));
    s += "      *) more=1; break ;;\n    esac\n  done\n  if [[ \"${words[CURRENT]}\" == -* ]]; then\n    case \"$at\" in\n";
    for (name, opts) in commands() {
        s += &format!("      \" {name}\") w=({opts}) ;;\n");
    }
    s += "    esac\n  elif [[ -z \"$more\" ]]; then\n    case \"$at\" in\n";
    for p in paths() {
        let key = p.iter().map(|w| format!(" {w}")).collect::<String>();
        s += &format!("      \"{key}\") w=({}) ;;\n", next_words(&p).join(" "));
    }
    s + "    esac\n  fi\n  (( ${#w} )) && compadd -a w || _files\n}\nif [[ \"${funcstack[1]}\" == _mzlab-cli ]]; then\n  _mzlab_cli \"$@\"\nelse\n  compdef _mzlab_cli mzlab-cli\nfi\n"
}

fn fish() -> String {
    let mut s = String::from(
        "# fish completion for mzlab-cli: save as ~/.config/fish/completions/mzlab-cli.fish\nfunction __mzlab_at\n  set -l t (commandline -opc)\n  set -e t[1]\n  test \"$t\" = \"$argv\"\nend\nfunction __mzlab_option\n  string match -q -- '-*' (commandline -ct); or return 1\n  set -l t (commandline -opc)\n  set -e t[1]\n  set -l n (count $argv)\n  test (count $t) -ge $n; and test \"$t[1..$n]\" = \"$argv\"\nend\n",
    );
    for p in paths() {
        s += &format!(
            "complete -c mzlab-cli -f -n '__mzlab_at {}' -a '{}'\n",
            p.join(" "),
            next_words(&p).join(" ")
        );
    }
    for (name, opts) in commands() {
        s += &format!("complete -c mzlab-cli -n '__mzlab_option {name}' -a '{opts}'\n");
    }
    s
}

fn run_with(shell: &str, args: Vec<String>) -> Outcome {
    if let Some(a) = args.first() {
        return Outcome::fail(&format!("unknown argument {a}"));
    }
    let text = match shell {
        "bash" => bash(),
        "zsh" => zsh(),
        _ => fish(),
    };
    Outcome::ok(text.into_bytes())
}

pub(crate) static TABLE: &[Entry] = &[
    Entry::new(
        "completions bash",
        "mzlab-cli completions bash   bash script",
        |a| run_with("bash", a),
    ),
    Entry::new(
        "completions zsh",
        "mzlab-cli completions zsh   zsh completion script",
        |a| run_with("zsh", a),
    ),
    Entry::new(
        "completions fish",
        "mzlab-cli completions fish   fish script",
        |a| run_with("fish", a),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_script_names_every_group_and_hides_help_md() {
        for s in [bash(), zsh(), fish()] {
            for g in ["flow", "file", "peak", "msn", "ion", "completions"] {
                assert!(s.contains(g), "{g} missing");
            }
            assert!(!s.contains("help-md"));
        }
    }

    #[test]
    fn every_script_completes_every_option_of_every_command() {
        for (script, open) in [(bash(), "words=\""), (zsh(), "w=("), (fish(), "-a '")] {
            for e in entries().filter(|e| e.name != "help-md") {
                let opts = options(e).join(" ");
                assert!(opts.contains("--help"), "{}", e.name);
                assert!(script.contains(&format!("{open}{opts}")), "{}", e.name);
            }
        }
        assert!(
            options(super::super::find(&["features".into()]).unwrap().0).contains(&"--out".into())
        );
        // `path` is $PATH in zsh
        assert!(!zsh().contains("local path"));
    }

    // The bash script, sourced in a real shell, completes `mzlab-cli fl` to `flow` and `mzlab-cli flow ru` to `run`.
    #[test]
    fn bash_script_completes_in_a_real_shell() {
        let complete = |line: &str, cword: usize| {
            let script = format!(
                "{}\nCOMP_WORDS=({line}); COMP_CWORD={cword}; _mzlab_cli; echo \"${{COMPREPLY[*]}}\"",
                bash()
            );
            let o = std::process::Command::new("bash")
                .args(["-c", &script])
                .output()
                .unwrap();
            String::from_utf8(o.stdout).unwrap().trim().to_string()
        };
        assert_eq!(complete("mzlab-cli fl", 1), "flow");
        assert_eq!(complete("mzlab-cli flow ru", 2), "run");
        // the options of a command, also after its files; a file name itself is left to the shell
        assert_eq!(complete("mzlab-cli file info --sa", 3), "--sample");
        assert_eq!(complete("mzlab-cli file info a.mzML --ou", 4), "--out");
        assert_eq!(complete("mzlab-cli msn rules sum --he", 4), "--help");
        assert_eq!(complete("mzlab-cli file info a.mzML in", 4), "");
    }
}
