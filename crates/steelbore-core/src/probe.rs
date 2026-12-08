// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Asking an external tool to describe itself: `<exec…> describe --json` or
//! `<exec…> schema --json` (SBC-SRS-026, PLAN P-024).
//!
//! The question goes through the [`Probe`] trait so the registry commands
//! can be tested without spawning anything. [`ProcessProbe`] is the real
//! one: it runs the tool with stdin closed, stderr discarded and a deadline,
//! and accepts only a JSON answer on stdout with exit status 0.
//!
//! [`query_all`] asks several tools at once, one thread each. The work is a
//! wait on another process, so the threads overlap the waits rather than
//! compete for a core; the number of tools is small (one per installed
//! Spacecraft tool), so a pool would add nothing.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long a tool gets to answer before it is stopped.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// The two questions a tool can be asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// `describe --json`: the compact manifest.
    Describe,
    /// `schema --json`: the full JSON Schema.
    Schema,
}

impl Question {
    /// The subcommand that asks it.
    #[must_use]
    pub const fn verb(self) -> &'static str {
        match self {
            Self::Describe => "describe",
            Self::Schema => "schema",
        }
    }
}

/// Asks a tool a [`Question`].
pub trait Probe: Sync {
    /// Runs `exec` with the question and returns the answer's `data` (or
    /// the whole document when it has no envelope).
    ///
    /// # Errors
    ///
    /// A one-line reason when the tool cannot be run, fails, is too slow or
    /// does not answer in JSON.
    fn ask(&self, exec: &[String], question: Question) -> Result<Value, String>;
}

/// Runs the tool as a child process.
#[derive(Debug, Clone, Copy)]
pub struct ProcessProbe {
    /// How long the tool gets to answer.
    pub timeout: Duration,
}

impl Default for ProcessProbe {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

impl Probe for ProcessProbe {
    fn ask(&self, exec: &[String], question: Question) -> Result<Value, String> {
        let (program, prefix) = exec.split_first().ok_or("no program to run")?;
        let mut child = Command::new(program)
            .args(prefix)
            .args([question.verb(), "--json"])
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run `{program}`: {e}"))?;
        // Read stdout on its own thread: a tool that writes more than the
        // pipe holds would otherwise block, and never exit, while we wait.
        let mut stdout = child.stdout.take().ok_or("no stdout pipe")?;
        let reader = thread::spawn(move || {
            let mut buf = Vec::new();
            stdout.read_to_end(&mut buf).map(|_| buf)
        });
        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "`{program}` did not answer within {} s",
                        self.timeout.as_secs()
                    ));
                }
                Ok(None) => thread::sleep(Duration::from_millis(10)),
                Err(e) => return Err(format!("cannot wait for `{program}`: {e}")),
            }
        };
        let bytes = reader
            .join()
            .map_err(|_panic| "the reader thread failed".to_owned())?
            .map_err(|e| format!("cannot read `{program}`'s answer: {e}"))?;
        if !status.success() {
            return Err(format!("`{program} {}` failed: {status}", question.verb()));
        }
        let doc: Value = serde_json::from_slice(&bytes)
            .map_err(|e| format!("`{program}` did not answer in JSON: {e}"))?;
        Ok(unwrap_envelope(doc))
    }
}

/// The `data` of a CLI Standard envelope, or the document itself.
fn unwrap_envelope(doc: Value) -> Value {
    match doc {
        Value::Object(mut map) if map.contains_key("metadata") && map.contains_key("data") => {
            map.remove("data").unwrap_or(Value::Null)
        }
        other => other,
    }
}

/// Asks every tool in `execs` the same question at once; the answers come
/// back in the same order.
pub fn query_all(
    probe: &dyn Probe,
    execs: &[&[String]],
    question: Question,
) -> Vec<Result<Value, String>> {
    thread::scope(|scope| {
        let handles: Vec<_> = execs
            .iter()
            .map(|exec| scope.spawn(move || probe.ask(exec, question)))
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("the probe panicked".to_owned()))
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::{Value, json};

    use super::{Probe, ProcessProbe, Question, query_all, unwrap_envelope};

    fn sh(script: &str) -> Vec<String> {
        // `sh -c SCRIPT NAME` runs SCRIPT with the appended words as "$@".
        vec![
            "sh".to_owned(),
            "-c".to_owned(),
            script.to_owned(),
            "tool".to_owned(),
        ]
    }

    #[test]
    fn the_envelope_is_unwrapped() {
        assert_eq!(
            unwrap_envelope(json!({"metadata": {}, "data": [1]})),
            json!([1])
        );
        assert_eq!(unwrap_envelope(json!({"tool": "x"})), json!({"tool": "x"}));
    }

    #[test]
    fn a_tool_is_asked_with_the_verb_and_json() {
        let probe = ProcessProbe::default();
        let exec = sh(r#"printf '{"metadata":{},"data":{"argv":"%s %s"}}' "$1" "$2""#);
        assert_eq!(
            probe.ask(&exec, Question::Describe),
            Ok(json!({"argv": "describe --json"}))
        );
    }

    #[test]
    fn failures_are_reasons_not_panics() {
        let probe = ProcessProbe {
            timeout: Duration::from_millis(200),
        };
        let cases = [
            (sh("exit 3"), "failed"),
            (sh("echo not json"), "JSON"),
            (sh("sleep 5"), "did not answer"),
            (vec!["steelbore-no-such-program".to_owned()], "cannot run"),
            (Vec::new(), "no program"),
        ];
        for (exec, expected) in cases {
            let err = probe
                .ask(&exec, Question::Schema)
                .expect_err("the probe fails");
            assert!(err.contains(expected), "{err:?} lacks {expected:?}");
        }
    }

    #[test]
    fn tools_are_asked_concurrently_and_answers_keep_their_order() {
        let probe = ProcessProbe::default();
        let slow = sh(r#"sleep 0.3; echo '"slow"'"#);
        let fast = sh(r#"echo '"fast"'"#);
        let started = std::time::Instant::now();
        let answers = query_all(&probe, &[&slow, &slow, &fast], Question::Describe);
        assert!(
            started.elapsed() < Duration::from_millis(550),
            "ran in turn"
        );
        let values: Vec<Value> = answers.into_iter().map(|a| a.expect("answers")).collect();
        assert_eq!(values, [json!("slow"), json!("slow"), json!("fast")]);
    }
}
