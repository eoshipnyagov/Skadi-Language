#[path = "support/cost_probe.rs"]
mod cost_probe;
mod support;

const SIZES: [usize; 3] = [32, 128, 512];

fn measure(
    name: &str,
    n: usize,
    source: String,
    expected: String,
    flags: &[&str],
) -> Option<[i64; 10]> {
    let stats = cost_probe::measure(&source, &expected, flags)?;
    eprintln!(
        "COST name={name} size={n} opt={} metrics={stats:?}",
        if flags.is_empty() { "O0" } else { "O2" }
    );
    Some(stats)
}

#[test]
fn text_binding_read_cost_has_no_size_dependent_scans_or_allocations() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            let source = format!(
                "new Text text = \"{}\"\ncost_reset()\nnew Int count = 0\nnew Int i = 0\nwhile i < len(text) {{ if text[i] == 'a' {{ count = count + 1 }}\ni = i + 1 }}\ncost_end()\noutput(count)",
                "a".repeat(n)
            );
            let Some(s) = measure("text_read", n, source, n.to_string(), &flags) else {
                return;
            };
            assert_eq!((s[0], s[2], s[3], s[5]), (0, 0, 0, 0));
        }
    }
}

#[test]
fn scalar_list_read_and_metadata_queries_do_not_copy_the_list() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            let source = format!(
                "new Int List values = []\nnew Int i = 0\nwhile i < {n} {{ values.push(i)\ni = i + 1 }}\ncost_reset()\nnew Int sum = 0\ni = 0\nwhile i < len(values) {{ sum = sum + values[i] + len(values)\ni = i + 1 }}\ncost_end()\noutput(sum)"
            );
            let Some(s) = measure(
                "list_read",
                n,
                source,
                (n * (n - 1) / 2 + n * n).to_string(),
                &flags,
            ) else {
                return;
            };
            assert_eq!((s[0], s[2], s[3], s[5], s[6]), (0, 0, 0, 0, 0));
        }
    }
}

#[test]
fn required_value_copies_are_distinguished_from_view_access() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            for (mode, signature, argument) in [("view", "view", "view"), ("value", "", "")] {
                let source = format!(
                    "fn count({signature} Int List values) returns Int {{ return len(values) }}\nnew Int List values = []\nnew Int i = 0\nwhile i < {n} {{ values.push(i)\ni = i + 1 }}\ncost_reset()\nnew Int result = count({argument} values)\ncost_end()\noutput(result)"
                );
                let Some(s) = measure(mode, n, source, n.to_string(), &flags) else {
                    return;
                };
                if mode == "view" {
                    assert_eq!((s[0], s[2], s[5]), (0, 0, 0));
                } else {
                    assert!(
                        s[0] > 0 && s[1] > 0,
                        "value-copy guarantee requires independent storage"
                    );
                }
            }
        }
    }
}

#[test]
fn text_list_growth_and_copy_expose_storage_membership_work() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            for mode in ["grow", "copy"] {
                let setup = format!(
                    "new Text List words = []\nnew Int i = 0\nwhile i < {n} {{ words.push(\"data\")\ni = i + 1 }}"
                );
                let source = if mode == "grow" {
                    format!("cost_reset()\n{setup}\ncost_end()\noutput(len(words))")
                } else {
                    format!(
                        "{setup}\ncost_reset()\nnew Text List copied = words\ncost_end()\noutput(len(copied))"
                    )
                };
                let Some(s) = measure(mode, n, source, n.to_string(), &flags) else {
                    return;
                };
                // Audit observation, not a requirement to retain the quadratic implementation.
                assert!(
                    s[6] <= (n * (n - 1) / 2) as i64,
                    "membership work regressed beyond current upper bound"
                );
                assert!(s[0] > 0);
            }
        }
    }
}

#[test]
fn fixed_memory_allocations_do_not_call_the_host_allocator() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            let source = format!(
                "Memory pool = memory(1mb)\ncost_reset()\nnew Int count = 0\nplace in pool {{ new Int i = 0\nwhile i < {n} {{ new Text item = concat(\"a\", \"b\")\ncount = count + len(item)\ni = i + 1 }} }} on error {{ return 1 }}\npool.clear()\ncost_end()\noutput(count)"
            );
            let Some(s) = measure("memory_fixed", n, source, (2 * n).to_string(), &flags) else {
                return;
            };
            assert_eq!((s[0], s[2]), (0, 0));
            assert!(s[5] <= (4 * n) as i64);
        }
    }
}

#[test]
fn channel_scalar_and_text_payload_costs_are_reported_separately() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            for payload in ["Int", "Text"] {
                let body = if payload == "Int" {
                    format!(
                        "Channel(Int) messages = channel(1)\nnew Int result = 0\nnew Int sum = 0\ncost_reset()\nnew Int i = 0\nwhile i < {n} {{ messages.send(1)\nresult = messages.receive() on error {{ return 1 }}\nsum = sum + result\ni = i + 1 }}\ncost_end()\noutput(sum)\nmessages.close()"
                    )
                } else {
                    format!(
                        "Channel(Text) messages = channel(1)\nnew Text source = \"payload\"\nnew Text result = \"\"\nnew Int sum = 0\ncost_reset()\nnew Int i = 0\nwhile i < {n} {{ messages.send(source)\nresult = messages.receive() on error {{ return 1 }}\nsum = sum + len(result)\ni = i + 1 }}\ncost_end()\noutput(sum)\nmessages.close()"
                    )
                };
                let Some(s) = measure(
                    payload,
                    n,
                    body,
                    (n * if payload == "Int" { 1 } else { 7 }).to_string(),
                    &flags,
                ) else {
                    return;
                };
                if payload == "Int" {
                    assert_eq!((s[0], s[2], s[3]), (0, 0, 0));
                } else {
                    assert_eq!(s[0], n as i64);
                    assert!(
                        s[3] <= (2 * n) as i64,
                        "do not rescan message snapshots during bookkeeping"
                    );
                }
            }
        }
    }
}

#[test]
fn fixed_domain_types_do_not_allocate_dynamic_payloads() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            let source = format!(
                "new Duration step = 1ms\nnew ByteSize bytes = 1kb\nnew Angle angle = 90deg\nnew Vec2 point = {{x = 1.0, y = 2.0}}\nnew Int sum = 0\ncost_reset()\nnew Int i = 0\nwhile i < {n} {{ if as_nanoseconds(step) == 1000000 and as_bytes(bytes) == 1024 and as_radians(angle) > 1.0 and point.x == 1.0 {{ sum = sum + 1 }}\ni = i + 1 }}\ncost_end()\noutput(sum)"
            );
            let Some(s) = measure("domains", n, source, n.to_string(), &flags) else {
                return;
            };
            assert_eq!((s[0], s[2], s[3], s[5]), (0, 0, 0, 0));
        }
    }
}

#[test]
fn struct_snapshot_cost_tracks_payload_not_container_size() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            let source = format!(
                "struct Item {{ Text first Text second }}\nnew Item original = {{first = \"aa\", second = \"bb\"}}\ncost_reset()\nnew Int sum = 0\nnew Int i = 0\nwhile i < {n} {{ new Item copied = original\nsum = sum + len(copied.first) + len(copied.second)\ni = i + 1 }}\ncost_end()\noutput(sum)"
            );
            let Some(s) = measure("struct_copy", n, source, (4 * n).to_string(), &flags) else {
                return;
            };
            assert_eq!(s[0], (2 * n) as i64);
            assert!(
                s[3] <= (2 * n) as i64,
                "do not rescan freshly copied fields"
            );
            assert_eq!(s[5], (6 * n) as i64);
        }
    }
}

#[test]
fn growing_memory_uses_geometric_chunks_not_one_host_allocation_per_value() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            let source = format!(
                "Memory pool = memory(64b, allow grow)\ncost_reset()\nnew Int count = 0\nplace in pool {{ new Int i = 0\nwhile i < {n} {{ new Text item = concat(\"a\", \"b\")\ncount = count + len(item)\ni = i + 1 }} }} on error {{ return 1 }}\npool.clear()\ncost_end()\noutput(count)"
            );
            let Some(s) = measure("memory_grow_clear", n, source, (2 * n).to_string(), &flags)
            else {
                return;
            };
            assert!(s[0] <= (2 * (n.ilog2() + 8)) as i64);
            assert_eq!(s[2], 0);
            assert_eq!(s[5], (2 * n) as i64);
        }
    }
}

#[test]
fn repeated_text_list_replacement_reports_retained_history_cost() {
    for flags in [vec![], vec!["-O2"]] {
        for n in SIZES {
            let source = format!(
                "new Text List words = [\"a\"]\ncost_reset()\nnew Int i = 0\nwhile i < {n} {{ words[0] = \"b\"\ni = i + 1 }}\ncost_end()\noutput(len(words))"
            );
            let Some(s) = measure("list_history", n, source, "1".to_string(), &flags) else {
                return;
            };
            assert!(s[6] <= (n * (n + 1) / 2) as i64);
            assert!(s[1] >= 0);
        }
    }
}
