//! Cancellable captured processes for TUI workers; ordinary CLI execution is unchanged.
use std::{
    cell::RefCell,
    io::{self, Read},
    process::{Command, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
    thread,
    time::Duration,
};

#[derive(Clone)]
pub struct Context {
    pub cancelled: Arc<AtomicBool>,
    pub stream: SyncSender<String>,
}
thread_local! { static CONTEXT: RefCell<Option<Context>> = const { RefCell::new(None) }; }

pub fn with_context<T>(context: Context, work: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            CONTEXT.with(|c| *c.borrow_mut() = None);
        }
    }
    CONTEXT.with(|c| *c.borrow_mut() = Some(context));
    let _reset = Reset;
    work()
}
pub fn cancelled() -> bool {
    CONTEXT.with(|c| {
        c.borrow()
            .as_ref()
            .is_some_and(|c| c.cancelled.load(Ordering::Relaxed))
    })
}

pub fn output(command: &mut Command) -> io::Result<Output> {
    let context = CONTEXT.with(|c| c.borrow().clone());
    let Some(context) = context else {
        return command.output();
    };
    if context.cancelled.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Operation cancelled",
        ));
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let _ = context
        .stream
        .try_send(format!("[process] {:?}\n", command.get_program()));
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let reader =
        |mut input: Box<dyn Read + Send>, label: &'static str, stream: SyncSender<String>| {
            thread::spawn(move || {
                let mut collected = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = match input.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    let _ = stream
                        .try_send(format!("[{label}] {}", String::from_utf8_lossy(&buf[..n])));
                    // Keep final output bounded as well as the channel and live log.
                    let keep = n.min((8 * 1024 * 1024usize).saturating_sub(collected.len()));
                    collected.extend_from_slice(&buf[..keep]);
                }
                collected
            })
        };
    let out = reader(Box::new(stdout), "stdout", context.stream.clone());
    let err = reader(Box::new(stderr), "stderr", context.stream.clone());
    let status = loop {
        if context.cancelled.load(Ordering::Relaxed) {
            #[cfg(windows)]
            {
                let _ = Command::new("taskkill")
                    .args(["/PID", &child.id().to_string(), "/T", "/F"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            #[cfg(unix)]
            unsafe {
                // The child owns its process group; do not signal the TUI's group.
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.kill();
            let _ = child.wait();
            // Readers are detached here: an unusual surviving descendant must not block cancellation.
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Operation cancelled",
            ));
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        thread::sleep(Duration::from_millis(20));
    };
    // A descendant can keep a pipe open after its parent exits. Wait responsively,
    // allowing cancellation rather than blocking in join().
    while !out.is_finished() || !err.is_finished() {
        if context.cancelled.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Operation cancelled",
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(Output {
        status,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, sync::mpsc, time::Instant};
    #[test]
    fn helper_process() {
        if std::env::var_os("SKADI_TEST_IO_CHILD").is_some() {
            println!("ready: привет");
            io::stdout().flush().unwrap();
            thread::sleep(Duration::from_secs(20));
        }
    }
    #[test]
    fn output_streams_before_exit_and_cancellation_stops_the_child() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let (stream, rx) = mpsc::sync_channel(256);
        let (result_tx, result_rx) = mpsc::channel();
        let context = Context {
            cancelled: cancelled.clone(),
            stream,
        };
        thread::spawn(move || {
            let result = with_context(context, || {
                output(
                    Command::new(std::env::current_exe().unwrap())
                        .args([
                            "--exact",
                            "process_io::tests::helper_process",
                            "--nocapture",
                        ])
                        .env("SKADI_TEST_IO_CHILD", "1"),
                )
            });
            result_tx.send(result).unwrap();
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut text = String::new();
        while !text.contains("ready: привет") && Instant::now() < deadline {
            if let Ok(chunk) = rx.recv_timeout(Duration::from_millis(100)) {
                text.push_str(&chunk);
            }
        }
        assert!(
            text.contains("ready: привет"),
            "did not stream before child exit: {text}"
        );
        assert!(result_rx.try_recv().is_err());
        cancelled.store(true, Ordering::Relaxed);
        let error = result_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }
}
