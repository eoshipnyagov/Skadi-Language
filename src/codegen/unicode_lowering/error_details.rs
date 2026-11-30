use super::*;

pub(super) const DECLARATION: &str =
    "\ntypedef struct { int32_t reason; int64_t user_code; } SkUnicodeErrorInfo;\n";

impl Lowerer {
    pub(super) fn bind_error_snapshot(&mut self, handler: &BlockStatement) -> Result<(), String> {
        if let Some(name) = &handler.error_binding {
            self.needs_error_details = true;
            if self.options.target != CTarget::Desktop {
                return Err(self.error(
                    "named on error handlers are currently supported on desktop targets only",
                ));
            }
            let code = self.id();
            self.write(format!(
                "const SkUnicodeErrorInfo {code} = sk_error_capture(sk_unicode_failure);"
            ));
            self.bind(
                name,
                Variable {
                    ty: Type::ErrorInfo,
                    code,
                    external: false,
                },
            );
        }
        Ok(())
    }

    pub(super) fn error_method(
        &mut self,
        name: &str,
        args: &[Expression],
    ) -> Result<Option<Value>, String> {
        let Some((receiver, "matches")) = name.rsplit_once('.') else {
            return Ok(None);
        };
        let Ok(value) = self.place(receiver) else {
            return Ok(None);
        };
        if value.ty != Type::ErrorInfo {
            return Ok(None);
        }
        let code = self.expression(&args[0])?;
        let reason = crate::error_reasons::index("UserError").unwrap();
        Ok(Some(self.scalar(
            Type::Bool,
            format!(
                "(({}).reason == {reason} && ({}).user_code == (int64_t)({}))",
                value.code, value.code, code.code
            ),
        )))
    }
}

pub(super) fn runtime(channels: bool) -> String {
    let names = crate::error_reasons::REASONS
        .iter()
        .map(|(name, _)| format!("{name:?}"))
        .collect::<Vec<_>>()
        .join(",");
    let messages = crate::error_reasons::REASONS
        .iter()
        .map(|(_, message)| format!("{message:?}"))
        .collect::<Vec<_>>()
        .join(",");
    let reason = |name| crate::error_reasons::index(name).unwrap();
    let channel_cases = if channels {
        format!(
            "case SK_UNICODE_FAILURE_CHANNEL: switch (failure.code) {{ case SK_CHANNEL_CLOSED: value.reason={}; break; case SK_CHANNEL_CANCELLED: value.reason={}; break; case SK_CHANNEL_TIMED_OUT: value.reason={}; break; case SK_CHANNEL_NO_MEMORY: value.reason={}; break; }} break;",
            reason("Closed"),
            reason("Stopped"),
            reason("TimedOut"),
            reason("OutOfMemory")
        )
    } else {
        String::new()
    };
    format!(
        r#"
static SkUnicodeErrorInfo sk_error_capture(SkUnicodeFailure failure) {{
    SkUnicodeErrorInfo value = {{{io},0}};
    switch (failure.kind) {{
    case SK_UNICODE_FAILURE_MEMORY: value.reason={oom}; break;
    case SK_UNICODE_FAILURE_USER: value.reason={user}; value.user_code=failure.code; break;
    case SK_UNICODE_FAILURE_TASK_TIMEOUT: value.reason={timeout}; break;
    case SK_UNICODE_FAILURE_VALUE: value.reason={invalid}; break;
    case SK_UNICODE_FAILURE_VISUAL:
        if (failure.code == 1) value.reason={closed};
        if (failure.code == 3) value.reason={invalid};
        if (failure.code == 4) value.reason={oom};
        break;
    case SK_UNICODE_FAILURE_EMPTY: value.reason={empty}; break;
    case SK_UNICODE_FAILURE_SOURCE:
        switch (failure.code) {{
        case SK_UNICODE_TEXT_EOF: value.reason={eof}; break;
        case SK_UNICODE_TEXT_INVALID_UTF8: value.reason={utf8}; break;
        case SK_UNICODE_TEXT_INVALID_PATH: value.reason={path}; break;
        case SK_UNICODE_TEXT_NO_MEMORY: value.reason={oom}; break;
        case SK_UNICODE_TEXT_NOT_FOUND: value.reason={missing}; break;
        case SK_UNICODE_TEXT_PERMISSION_DENIED: value.reason={permission}; break;
        case SK_UNICODE_TEXT_EMPTY_SEPARATOR: case SK_UNICODE_TEXT_INVALID_SYMBOL:
        case SK_UNICODE_TEXT_LENGTH_LIMIT: case SK_UNICODE_TEXT_SIZE_OVERFLOW:
            value.reason={invalid}; break;
        default: break;
        }} break;
    {channel_cases}
    default: break;
    }}
    return value;
}}
static bool sk_error_output(SkUnicodeErrorInfo value) {{
    static const char *names[] = {{{names}}};
    static const char *messages[] = {{{messages}}};
    if (value.reason == {user}) return fprintf(stdout,"UserError(%lld)",(long long)value.user_code) >= 0;
    unsigned index = (unsigned)value.reason < sizeof(names)/sizeof(*names) ? (unsigned)value.reason : {io};
    return fputs(names[index],stdout) != EOF && fputs(": ",stdout) != EOF && fputs(messages[index],stdout) != EOF;
}}
"#,
        io = reason("IoError"),
        oom = reason("OutOfMemory"),
        user = reason("UserError"),
        timeout = reason("TimedOut"),
        invalid = reason("InvalidValue"),
        closed = reason("Closed"),
        empty = reason("EmptyList"),
        eof = reason("EndOfInput"),
        utf8 = reason("InvalidUtf8"),
        path = reason("InvalidPath"),
        missing = reason("NotFound"),
        permission = reason("PermissionDenied")
    )
}
