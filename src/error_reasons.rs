// Public names are nominal variants, not public numeric error codes.
pub(crate) const REASONS: &[(&str, &str)] = &[
    ("EndOfInput", "end of input"),
    ("NotFound", "file or directory not found"),
    ("PermissionDenied", "permission denied"),
    ("InvalidUtf8", "invalid UTF-8 text"),
    ("InvalidPath", "invalid path"),
    ("InvalidValue", "invalid value"),
    ("EmptyList", "list is empty"),
    ("OutOfMemory", "not enough memory"),
    ("TimedOut", "operation timed out"),
    ("Closed", "channel is closed"),
    ("Stopped", "operation was stopped"),
    ("UserError", "user error"),
    ("IoError", "input/output operation failed"),
];

pub(crate) fn index(name: &str) -> Option<usize> {
    REASONS.iter().position(|(candidate, _)| *candidate == name)
}
