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
//! [`query_all`] asks several tools at once, one thread each, at most
//! [`MAX_CONCURRENT`] at a time. The work is a wait on another process, so
//! the threads overlap the waits rather than compete for a core.
//!
//! Every answer is bounded: [`ANSWER_MAX_BYTES`] of output, and the
//! deadline covers both the tool's exit and the end of its output. On Unix
//! the tool runs in a process group of its own, and a missed deadline kills
//! the whole group: a background process the tool left holding its stdout
//! goes too, so repeated discovery leaves nothing behind.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long a tool gets to answer before it is stopped.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// The largest answer read, in bytes. A schema document is tens of
/// kilobytes; a tool that writes more is not answering the question, and
/// its output is not held in memory whole.
pub const ANSWER_MAX_BYTES: u64 = 1024 * 1024;

/// The most tools asked at the same time; the rest wait for a free slot.
pub const MAX_CONCURRENT: usize = 8;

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
        let mut command = Command::new(program);
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command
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
        // The bytes come back over a channel, so the wait for them has a
        // deadline too: a descendant that keeps the pipe open is left
        // behind rather than waited for.
        let stdout = child.stdout.take().ok_or("no stdout pipe")?;
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            let mut buf = Vec::new();
            let read = stdout
                .take(ANSWER_MAX_BYTES + 1)
                .read_to_end(&mut buf)
                .map(|_| buf);
            // The receiver is gone only when the deadline passed.
            let _ = send.send(read);
        });
        let deadline = Instant::now() + self.timeout;
        let too_slow = || {
            format!(
                "`{program}` did not answer within {} s",
                self.timeout.as_secs()
            )
        };
        loop {
            match has_exited(&mut child) {
                Ok(true) => break,
                Ok(false) if Instant::now() >= deadline => {
                    stop(&mut child, true);
                    return Err(too_slow());
                }
                Ok(false) => thread::sleep(Duration::from_millis(10)),
                // Reaped by the kernel already (an inherited `SIGCHLD`
                // ignore): its ID is free, so nothing may be signalled.
                Err(e) if already_reaped(&e) => {
                    return Err(format!("cannot wait for `{program}`: {e}"));
                }
                Err(e) => {
                    stop(&mut child, true);
                    return Err(format!("cannot wait for `{program}`: {e}"));
                }
            }
        }
        let bytes = receive
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_timeout| {
                // The tool exited, but something it started still holds
                // the pipe: stopping the group closes it and ends the reader.
                stop(&mut child, EXIT_LEAVES_ZOMBIE);
                too_slow()
            })?
            .map_err(|e| format!("cannot read `{program}`'s answer: {e}"))?;
        // Reaped only now: until here the tool's ID stayed taken, so no
        // group kill above could reach a stranger's group.
        let status = child
            .wait()
            .map_err(|e| format!("cannot wait for `{program}`: {e}"))?;
        if bytes.len() as u64 > ANSWER_MAX_BYTES {
            return Err(format!(
                "`{program}` answered with more than {ANSWER_MAX_BYTES} bytes"
            ));
        }
        if !status.success() {
            return Err(format!("`{program} {}` failed: {status}", question.verb()));
        }
        let doc: Value = serde_json::from_slice(&bytes)
            .map_err(|e| format!("`{program}` did not answer in JSON: {e}"))?;
        Ok(unwrap_envelope(doc))
    }
}

/// Whether [`has_exited`] leaves an exited tool unreaped. On Linux it does
/// (`waitid` with `WNOWAIT`); elsewhere `try_wait` reaps it.
const EXIT_LEAVES_ZOMBIE: bool = cfg!(target_os = "linux");

/// Whether the tool has exited. On Linux the tool is left a zombie, so its
/// process ID, and with it the ID of its group, cannot be given to another
/// process until [`std::process::Child::wait`] reaps it.
fn has_exited(child: &mut std::process::Child) -> std::io::Result<bool> {
    #[cfg(target_os = "linux")]
    {
        use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
        waitid(WaitId::Pid(Pid::from_child(child)), options)
            .map(|status| status.is_some())
            .map_err(std::io::Error::from)
    }
    #[cfg(not(target_os = "linux"))]
    {
        child.try_wait().map(|status| status.is_some())
    }
}

/// Whether a wait failed because the tool was already reaped (`ECHILD`).
fn already_reaped(err: &std::io::Error) -> bool {
    #[cfg(unix)]
    {
        err.raw_os_error() == Some(rustix::io::Errno::CHILD.raw_os_error())
    }
    #[cfg(not(unix))]
    {
        let _ = err;
        false
    }
}

/// Kills the tool and, on Unix, every process in its group, then reaps it.
///
/// `unreaped` says the tool has not been reaped yet. Only then is the
/// group signalled: a reaped tool's ID is free, and a group by that number
/// may belong to someone else. A process that left the group (`setsid`)
/// is beyond reach either way.
fn stop(child: &mut std::process::Child, unreaped: bool) {
    #[cfg(unix)]
    if unreaped {
        // The tool leads the group and is unreaped, so the group ID is its
        // own; once every member has gone the call fails with ESRCH.
        let group = rustix::process::Pid::from_child(child);
        let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
    }
    #[cfg(not(unix))]
    let _ = unreaped;
    let _ = child.kill();
    let _ = child.wait();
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

/// Asks every tool in `execs` the same question, [`MAX_CONCURRENT`] at a
/// time; the answers come back in the same order.
pub fn query_all(
    probe: &dyn Probe,
    execs: &[&[String]],
    question: Question,
) -> Vec<Result<Value, String>> {
    let mut answers = Vec::with_capacity(execs.len());
    for batch in execs.chunks(MAX_CONCURRENT) {
        thread::scope(|scope| {
            let handles: Vec<_> = batch
                .iter()
                .map(|exec| scope.spawn(move || probe.ask(exec, question)))
                .collect();
            answers.extend(handles.into_iter().map(|h| {
                h.join()
                    .unwrap_or_else(|_panic| Err("the probe panicked".to_owned()))
            }));
        });
    }
    answers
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
            // Exits at once, but a background child keeps stdout open.
            (sh("sleep 5 & exit 0"), "did not answer"),
            (sh("head -c 1100000 /dev/zero"), "more than"),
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

    /// A background process the tool left behind is killed with it.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_missed_deadline_leaves_no_process_behind() {
        let marker = format!("steelbore-probe-orphan-{}", std::process::id());
        let probe = ProcessProbe {
            timeout: Duration::from_millis(300),
        };
        // `exec -a` names the sleeper so it can be found afterwards.
        let script = format!("(exec -a {marker} sleep 30) & exit 0");
        let exec = vec!["bash".to_owned(), "-c".to_owned(), script];
        let err = probe
            .ask(&exec, Question::Describe)
            .expect_err("the probe times out");
        assert!(err.contains("did not answer"), "{err:?}");
        std::thread::sleep(Duration::from_millis(100));
        let alive = std::fs::read_dir("/proc")
            .expect("/proc")
            .filter_map(Result::ok)
            .filter_map(|e| std::fs::read(e.path().join("cmdline")).ok())
            .any(|cmd| String::from_utf8_lossy(&cmd).starts_with(&marker));
        assert!(!alive, "the background sleeper outlived the probe");
    }

    #[test]
    fn more_tools_than_slots_are_all_answered_in_order() {
        let probe = ProcessProbe::default();
        let execs: Vec<Vec<String>> = (0..super::MAX_CONCURRENT + 3)
            .map(|i| sh(&format!("echo {i}")))
            .collect();
        let refs: Vec<&[String]> = execs.iter().map(Vec::as_slice).collect();
        let answers = query_all(&probe, &refs, Question::Describe);
        let values: Vec<Value> = answers.into_iter().map(|a| a.expect("answers")).collect();
        let expected: Vec<Value> = (0..super::MAX_CONCURRENT + 3).map(Value::from).collect();
        assert_eq!(values, expected);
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
