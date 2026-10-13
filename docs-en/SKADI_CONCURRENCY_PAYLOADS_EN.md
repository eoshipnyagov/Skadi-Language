# Values Across Tasks

The current Unicode CLI supports List arguments/results in Task and List payloads
in Channel. The default is **value-copy, not shared mutable memory**.

```skadi
fn adjust(Int List values) returns Int List {
    values[0] = 9
    return values
}
new Int List source = [1, 2]
Task(Int List) work = run adjust(source)
source[0] = 7
new Int List result = wait work
output(source[0], "|", result[0]) // 7|9
```

Workers own independent List backing. Caller edits do not mutate worker state.
Results are owned values, not pointers to a terminated thread's stack.

Supported payloads include numeric scalars, Bool, Text/Path/Symbol/FileMode,
Time/Duration/ByteSize/Angle, Vec2/3/4/Color/Rect, supported Lists, and ordinary
structs whose fields recursively satisfy the same rules. Linear resources and
nested channels as messages remain forbidden. Regional values and borrowed Task
entry parameters keep their previous restrictions. Symbol/Char/Color/Rect/
FileMode Lists, record/nested/nominal Lists and Input snapshots are supported.
Containers own independent backing; additional payload types do not permit
shared mutable aliases.

```skadi
Channel(Int List) queue = channel(1)
new Int List source = [1, 2]
queue.send(source) on error { return 1 }
source[0] = 7
new Int List result = []
result = queue.receive() on error { return 2 }
output(result[0]) // 1
queue.close()
```

Send publishes an owning snapshot. Try_send returns false on rejection or payload
allocation failure. Its full/closed/contended preflight avoids an additional copy;
argument evaluation still has its normal effects and cost. Timed operations use
Duration and on error; timed_out distinguishes timeout from other failures.

Assignment failure preserves the previous destination. Receive-OOM consumes and
releases the queued message. Close permits draining already accepted messages;
unread owned payloads are released at final queue destruction.

Numeric List capture is O(n), normally one backing allocation. Heap Text Lists
copy slot arrays but may retain immutable Text blocks with atomic references:
there is no shared mutable array or GC. Path Lists also copy path bytes. Workers
do not copy captured List backing again on function entry. Unique temporary results
or literals may transfer backing instead of copying it again, without consuming
a live caller binding or creating a mutable alias. Same-heap wait transfers
an owned result; cross-region assignment may copy it. Explicit copies in source
code retain their ordinary cost. Scalar queue operations allocate no payload memory.

```sh
skadi quick-run examples/unicode-concurrency-payloads/main.skd
```
