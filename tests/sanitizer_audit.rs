mod support;

#[test]
fn requested_sanitizers_detect_deliberate_native_errors() {
    let Some(mode) = support::audit_sanitizer_mode() else {
        eprintln!("Sanitizer controls NOT EXECUTED: set SKADI_AUDIT_SANITIZERS explicitly.");
        return;
    };
    let cc = support::compiler().expect("explicit sanitizer audit requires a C compiler");
    let cases: &[(&str, &str)] = if mode == "address,undefined" {
        &[
            (
                "#include <stdlib.h>\nint main(void) { volatile int *p = malloc(sizeof(int)); *p = 7; free((void *)p); return *p; }\n",
                "AddressSanitizer: heap-use-after-free",
            ),
            (
                "#include <limits.h>\nint main(void) { volatile int high = INT_MAX; volatile int result = high + 1; return result; }\n",
                "signed integer overflow",
            ),
        ]
    } else {
        &[(
            // Synchronize startup, not the conflicting writes. Repeated accesses
            // avoid a one-shot startup race being missed by the runtime.
            "#include <pthread.h>\nstatic volatile int value;\nstatic pthread_barrier_t ready;\nstatic void *worker(void *unused) { (void)unused; pthread_barrier_wait(&ready); for (int i=0;i<10000;++i) value = 1; return 0; }\nint main(void) { pthread_t thread; if (pthread_barrier_init(&ready,0,2)) return 2; if (pthread_create(&thread, 0, worker, 0)) return 2; pthread_barrier_wait(&ready); for (int i=0;i<10000;++i) value = 2; pthread_join(thread, 0); pthread_barrier_destroy(&ready); return 0; }\n",
            "ThreadSanitizer: data race",
        )]
    };
    for (source, report) in cases {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, source, &workspace.0, &["-O1"]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "control error must be detected");
        assert!(stderr.contains(report), "expected {report}: {output:?}");
    }
}
