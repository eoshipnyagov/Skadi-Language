#[path = "support/cost_probe.rs"]
mod cost_probe;
mod support;

#[test]
fn full_and_closed_native_channels_reject_text_and_struct_without_snapshot_work() {
    for flags in [vec![], vec!["-O2"]] {
        for n in [32, 128, 512] {
            for closed in [false, true] {
                for record in [false, true] {
                    let payload = "x".repeat(n);
                    let (definitions, ty, value) = if record {
                        (
                            format!(
                                "struct Item {{ Text payload }}\nnew Item item = {{payload = \"{payload}\"}}\n"
                            ),
                            "Item",
                            "item",
                        )
                    } else {
                        (format!("new Text item = \"{payload}\"\n"), "Text", "item")
                    };
                    let setup = if closed {
                        "messages.close()".to_string()
                    } else {
                        format!("messages.send({value})")
                    };
                    let source = format!(
                        "{definitions}Channel({ty}) messages = channel(1)\n{setup}\ncost_reset()\nnew Int rejected = 0\nnew Int i = 0\nwhile i < {n} {{ if not messages.try_send({value}) {{ rejected = rejected + 1 }}\ni = i + 1 }}\ncost_end()\noutput(rejected)"
                    );
                    let Some(counts) = cost_probe::measure(&source, &n.to_string(), &flags) else {
                        return;
                    };
                    assert_eq!(counts[0], 0, "rejected payload allocations");
                    assert_eq!(counts[3], 0, "rejected payload scans");
                    assert_eq!(counts[5], 0, "rejected payload copies");
                }
            }
        }
    }
}

#[test]
fn accepted_sends_still_snapshot_and_deliver_the_payload() {
    for flags in [vec![], vec!["-O2"]] {
        let source = r#"
Channel(Text) messages = channel(1)
new Text source = "payload"
new Int delivered = 0
cost_reset()
new Int i = 0
while i < 128 {
    if messages.try_send(source) {
        new Text received = messages.receive()
        if received == source { delivered = delivered + 1 }
    }
    i = i + 1
}
cost_end()
output(delivered)
"#;
        let Some(counts) = cost_probe::measure(source, "128", &flags) else {
            return;
        };
        assert_eq!(
            counts[0], 128,
            "one independent message snapshot per accepted send"
        );
    }
}

#[test]
fn state_changes_between_preflight_and_enqueue_release_prepared_payload() {
    let source = r#"
Channel(Text) messages = channel(1)
new Text source = "payload"
output(messages.try_send(source))
output(source)
"#;
    let c = support::generate(source);
    let seam = "bool sent = sk_channel_try_send_raw(channel, &copy);";
    assert!(c.contains(seam));
    let Some(cc) = support::compiler() else {
        return;
    };
    for change in [
        "sk_channel_close(channel);",
        "const char *other = NULL;\n    if (!sk_channel_Text_copy(\"occupied\", &other)) abort();\n    if (!sk_channel_try_send_raw(channel, &other)) abort();",
    ] {
        // Unicode and legacy wrappers share the enqueue seam, but not their payload ABI.
        let legacy = c.find("static bool sk_channel_try_send_Text(").unwrap();
        let c = format!(
            "{}{}",
            &c[..legacy],
            c[legacy..].replacen(seam, &format!("{change}\n    {seam}"), 1)
        );
        let c = support::check_heap_allocations_at_exit(&c);
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &[], ""),
                &["false", "payload"],
            );
        }
    }
}

#[test]
fn lock_contention_returns_without_allocating_or_waiting() {
    let source = format!(
        "{}external fn inspect() returns Bool\nnew Int List dependency = []\nChannel(Text) messages = channel(1)\noutput(inspect())",
        cost_probe::DECLARATIONS
    );
    let mut c = cost_probe::instrument(&support::generate(&source));
    c.push_str(r#"
#if defined(_WIN32)
typedef struct { SkChannel *channel; HANDLE ready, release; } HeldLock;
static DWORD WINAPI hold_lock(void *opaque) {
    HeldLock *held = (HeldLock*)opaque;
    EnterCriticalSection(&held->channel->lock);
    SetEvent(held->ready);
    WaitForSingleObject(held->release, INFINITE);
    LeaveCriticalSection(&held->channel->lock);
    return 0;
}
#endif
bool inspect(void) {
    SkChannel *channel = sk_channel_create(1, sizeof(const char*));
    channel->drop_value = sk_channel_Text_drop;
#if defined(_WIN32)
    HeldLock held = {channel, CreateEvent(NULL, TRUE, FALSE, NULL), CreateEvent(NULL, TRUE, FALSE, NULL)};
    HANDLE thread = CreateThread(NULL, 0, hold_lock, &held, 0, NULL);
    if (!held.ready || !held.release || !thread) abort();
    WaitForSingleObject(held.ready, INFINITE);
#else
    pthread_mutex_lock(&channel->lock);
#endif
    cost_reset();
    bool denied = !sk_channel_payload_can_try_send(NULL);
    denied = denied && !sk_channel_try_send_Text(channel, "not copied");
    cost_end();
#if defined(_WIN32)
    SetEvent(held.release);
    WaitForSingleObject(thread, INFINITE);
    CloseHandle(thread); CloseHandle(held.ready); CloseHandle(held.release);
#else
    pthread_mutex_unlock(&channel->lock);
#endif
    bool ok = denied && cost_read(0) == 0 && cost_read(3) == 0 && cost_read(5) == 0;
    sk_channel_destroy(channel);
    return ok;
}
"#);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["true"]);
}
