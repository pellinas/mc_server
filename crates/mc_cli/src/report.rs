//! Informe de errores del CLI en stderr: etiquetas `error:`, `caused by:` y
//! `hint:`. El color usa secuencias SGR explicitas, no el `Display` de
//! `colored`, que depende de una decision global ligada a stdout.

use std::ffi::OsStr;
use std::io::{IsTerminal, Write};

use colored::Color;

use crate::error::Error;

const RESET: &str = "\x1b[0m";

/// Colorear solo si stderr es terminal y `NO_COLOR` no esta definida o esta vacia.
pub fn should_color(stderr_is_terminal: bool, no_color: Option<&OsStr>) -> bool {
    stderr_is_terminal && no_color.is_none_or(|v| v.is_empty())
}

fn label(text: &str, sgr: &str, color: bool) -> String {
    if color {
        format!("\x1b[{sgr}m{text}{RESET}")
    } else {
        text.to_string()
    }
}

/// Formatea el error, su cadena de `source()` y la pista opcional.
pub fn format_report(
    err: &(dyn std::error::Error + 'static),
    hint: Option<&str>,
    color: bool,
) -> String {
    let red = Color::Red.to_fg_str();
    let cyan = Color::Cyan.to_fg_str();
    let error_label = label("error:", &format!("1;{red}"), color);
    let caused_label = label("caused by:", "2", color);
    let hint_label = label("hint:", &cyan, color);

    let mut out = format!("{error_label} {err}\n");
    let mut source = err.source();
    while let Some(s) = source {
        out.push_str(&format!("  {caused_label} {s}\n"));
        source = s.source();
    }
    if let Some(h) = hint {
        out.push_str(&format!("  {hint_label} {h}\n"));
    }
    out
}

/// Escribe el informe en stderr. Ignora fallos de escritura (stderr cerrado).
pub fn print_report(err: &Error) {
    let stderr = std::io::stderr();
    let color = should_color(
        stderr.is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
    );
    let report = format_report(err, err.hint().as_deref(), color);
    let _ = stderr.lock().write_all(report.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use thiserror::Error as ThisError;

    #[derive(ThisError, Debug)]
    #[error("inner")]
    struct Inner;

    #[derive(ThisError, Debug)]
    #[error("middle")]
    struct Middle(#[source] Inner);

    #[derive(ThisError, Debug)]
    #[error("outer")]
    struct Outer(#[source] Middle);

    fn chain() -> Outer {
        Outer(Middle(Inner))
    }

    #[test]
    fn should_color_all_combinations() {
        let empty = OsStr::new("");
        let one = OsStr::new("1");
        assert!(should_color(true, None));
        assert!(should_color(true, Some(empty)));
        assert!(!should_color(true, Some(one)));
        assert!(!should_color(false, None));
        assert!(!should_color(false, Some(empty)));
        assert!(!should_color(false, Some(one)));
    }

    #[test]
    fn plain_report_exact_output() {
        let s = format_report(&chain(), Some("do this"), false);
        assert_eq!(
            s,
            "error: outer\n  caused by: middle\n  caused by: inner\n  hint: do this\n"
        );
    }

    #[test]
    fn no_hint_means_no_hint_line() {
        let s = format_report(&chain(), None, false);
        assert!(!s.contains("hint:"), "{s}");
    }

    #[test]
    fn plain_report_has_no_escape_codes() {
        let s = format_report(&chain(), Some("h"), false);
        assert!(!s.contains('\x1b'), "{s}");
    }

    #[test]
    fn colored_output_only_on_labels() {
        let s = format_report(&chain(), Some("h"), true);
        let lines: Vec<&str> = s.lines().collect();
        assert_eq!(lines.len(), 4, "{s}");
        let prefixes = [
            "\x1b[1;31merror:\x1b[0m ",
            "  \x1b[2mcaused by:\x1b[0m ",
            "  \x1b[2mcaused by:\x1b[0m ",
            "  \x1b[36mhint:\x1b[0m ",
        ];
        for (line, prefix) in lines.iter().zip(prefixes) {
            let rest = line.strip_prefix(prefix).unwrap_or_else(|| {
                panic!("line {line:?} should start with {prefix:?}");
            });
            assert!(!rest.contains('\x1b'), "{line:?}");
        }
    }
}
