#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

#[test]
fn e2e_task_and_channel_startup_faults_are_coded_without_starting_worker() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for (name, source, code, message, native_failure) in [
        (
            "task_context",
            "fn worker() { output(\"unexpected worker\") }\naudit_alloc(0)\nTask task = run worker()\nwait task\n",
            "SC-RT-301",
            "task context allocation failed",
            false,
        ),
        (
            "task_context_with_capture",
            "fn worker(Text text) { output(\"unexpected worker\") }\nnew Text value=\"capture\"\naudit_alloc(0)\nTask task = run worker(value)\nwait task\n",
            "SC-RT-301",
            "task context allocation failed",
            false,
        ),
        (
            "task_native",
            "fn worker() { output(\"unexpected worker\") }\nTask task = run worker()\nwait task\n",
            "SC-RT-301",
            "native task creation failed",
            true,
        ),
        (
            "channel_owner",
            "audit_alloc(0)\nChannel(Int) messages = channel(1)\nmessages.close()\n",
            "SC-RT-311",
            "channel allocation failed",
            false,
        ),
        (
            "channel_buffer",
            "audit_alloc(1)\nChannel(Int) messages = channel(1)\nmessages.close()\n",
            "SC-RT-311",
            "channel buffer allocation failed",
            false,
        ),
    ] {
        let source = format!("external fn audit_alloc(i32 skip)\n{source}");
        for formatted in [false, true] {
            let source = if formatted {
                v01::formatter::format_source(&source).unwrap()
            } else {
                source.clone()
            };
            let mut c = fault_cases::instrument_before_native_runtime(&support::generate(&source));
            // Startup failure terminates the process. No successful worker can
            // run, so the existing single-thread allocation observer is safe.
            let observer = "atexit(audit_verify_cleanup);";
            assert!(c.contains(observer));
            c = c.replace(observer, "atexit(audit_startup_verify);");
            let verify = r#"
static void audit_startup_verify(void) {
    if (audit_live_allocations || audit_live_files || audit_fault_hits != 1) {
        fprintf(stderr, "startup observer: allocations=%d files=%d hits=%d\n", audit_live_allocations, audit_live_files, audit_fault_hits);
        _Exit(3);
    }
}
"#;
            let seam = "typedef union {\n    long double long_double_value;";
            c = c.replacen(seam, &format!("{verify}\n{seam}"), 1);
            if native_failure {
                // Cross-platform seam avoids mocking the machine's global
                // CreateThread/pthread_create, and never launches a thread.
                let windows = "CreateThread(NULL, 0, sk_task_platform_entry, task, 0, NULL)";
                let posix = "pthread_create(&task->thread, NULL, sk_task_platform_entry, task)";
                assert!(c.contains(windows) && c.contains(posix));
                c = c
                    .replace(windows, "(++audit_fault_hits, (HANDLE)NULL)")
                    .replace(posix, "(++audit_fault_hits, 1)");
            }
            for flags in [vec![], vec!["-O2"]] {
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
                let output = support::execute(&exe, &workspace.0, &[], "");
                assert_eq!(
                    output.status.code(),
                    Some(1),
                    "{name} formatted={formatted} flags={flags:?}: {output:?}"
                );
                assert!(output.stdout.is_empty(), "{name}: worker must not start");
                let error = String::from_utf8_lossy(&output.stderr);
                assert!(
                    error.contains(code) && error.contains(message),
                    "{name}: {error}"
                );
                assert!(!error.contains("startup observer:"), "{name}: {error}");
            }
        }
    }
}
