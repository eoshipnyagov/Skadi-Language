//! Typed payload ownership adapters over the existing queue, locks and task wakeups.
use super::unicode_lowering::Type;

pub(super) fn suffix(ty: Type) -> String {
    match ty {
        Type::Record(id) => format!("record_{id}"),
        Type::ExternalRecord(id) => format!("external_record_{id}"),
        Type::ExternalRecordList(id) => format!("list_external_record_{id}"),
        Type::PodList(element) => format!("list_{}", super::unicode_pod_lists::suffix_for(element)),
        Type::AggregateList(id) => format!("aggregate_list_{id}"),
        Type::Nominal(id) => format!("nominal_{id}"),
        Type::NominalList(id) => format!("list_nominal_{id}"),
        Type::TextList => "list_text".into(),
        Type::PathList => "list_path".into(),
        Type::Path => "path".into(),
        Type::Symbol => "symbol".into(),
        Type::Char => "char".into(),
        Type::FileMode => "filemode".into(),
        Type::Color => "color".into(),
        Type::Rect => "rect".into(),
        ty => super::unicode_pod_lists::suffix(
            super::unicode_lowering::TaskValue::from_type(ty).unwrap(),
        ),
    }
}
pub(super) fn emit(payloads: &[Type]) -> String {
    let mut out = String::new();
    for ty in payloads {
        let c = ty.c();
        let suffix = suffix(*ty);
        let prefix = format!("sk_unicode_message_{suffix}");
        let (initial, finish, receive, drop) = if ty.managed() {
            let extra = if matches!(ty, Type::Record(_)) {
                ""
            } else {
                ",NULL"
            };
            out.push_str(&format!(
                "static void {prefix}_drop(void *value) {{ {}(({c}*)value); }}\n",
                ty.helper("drop")
            ));
            (
                ty.declare_empty("incoming", "NULL"),
                format!(
                    "if (status != SK_CHANNEL_OK) {{ {}(value); }}\n    {}",
                    ty.helper("drop"),
                    ty.reset_empty("*value", "NULL")
                ),
                format!(
                    "bool moved = {}(out,&incoming{extra}); {}(&incoming); return moved ? SK_CHANNEL_OK : SK_CHANNEL_NO_MEMORY;",
                    ty.helper("take"),
                    ty.helper("drop")
                ),
                format!("{prefix}_drop"),
            )
        } else {
            (
                format!("{c} incoming = ({c}){{0}};"),
                String::new(),
                "*out = incoming; return SK_CHANNEL_OK;".into(),
                "NULL".into(),
            )
        };
        out.push_str(&format!(r#"
static SkChannel *{prefix}_create(int64_t capacity, int *code) {{
    return sk_unicode_channel_create_typed(capacity,sizeof({c}),{drop},code);
}}
static int64_t {prefix}_send(SkChannel *channel, {c} *value, int64_t timeout) {{
    SkChannelStatus status = sk_channel_send_raw(channel,value,timeout);
    {finish}
    return status;
}}
static bool {prefix}_try_send(SkChannel *channel, {c} *value) {{
    SkChannelStatus status = sk_channel_try_send_raw(channel,value) ? SK_CHANNEL_OK : SK_CHANNEL_CLOSED;
    {finish}
    return status == SK_CHANNEL_OK;
}}
static int64_t {prefix}_receive(SkChannel *channel, {c} *out, int64_t timeout) {{
    {initial}
    SkChannelStatus status = sk_channel_receive_raw(channel,&incoming,timeout);
    if (status != SK_CHANNEL_OK) return status;
    {receive}
}}
"#));
    }
    out
}
