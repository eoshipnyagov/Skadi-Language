use super::*;

impl Type {
    pub(in crate::codegen) fn channel_payload(self) -> Option<Self> {
        match self {
            Self::ChannelText => Some(Self::Text),
            Self::Channel(payload) => Some(payload.ty()),
            _ => None,
        }
    }
}
impl Lowerer {
    fn channel_prefix(&mut self, payload: Type) -> String {
        if let Type::NominalList(id) = payload
            && !self.nominal_lists.contains(&id)
        {
            self.nominal_lists.push(id);
        }
        if let Type::ExternalRecordList(id) = payload
            && !self.external_record_lists.contains(&id)
        {
            self.external_record_lists.push(id);
        }
        self.needs_channels = true;
        if !self.channel_payloads.contains(&payload) {
            self.channel_payloads.push(payload);
        }
        if let Type::PodList(element) = payload
            && !self.pod_lists.contains(&element)
        {
            self.pod_lists.push(element);
        }
        format!(
            "sk_unicode_message_{}",
            super::super::unicode_payload_channels::suffix(payload)
        )
    }
    pub(super) fn typed_channel_create(
        &mut self,
        expected: Option<Type>,
        capacity: &Expression,
    ) -> Result<Value, String> {
        let ty = expected.ok_or_else(|| self.error("channel without payload type"))?;
        let payload = ty
            .channel_payload()
            .ok_or_else(|| self.error("channel payload type"))?;
        let prefix = self.channel_prefix(payload);
        let capacity_expression = capacity;
        let capacity = self.expression(capacity)?;
        if !capacity.ty.integer() {
            return Err(self.error("non-integer channel capacity"));
        }
        let code = if capacity.ty.numeric_unsigned() {
            format!(
                "({0} > INT64_MAX ? INT64_C(-1) : (int64_t){0})",
                capacity.code
            )
        } else {
            capacity.code
        };
        let result = self.temporary_type(ty, "NULL");
        let error = self.id();
        if self.options.target == CTarget::EspIdf
            && self.options.embedded.allocation == super::super::RuntimeAllocation::Static
        {
            let Expression::LiteralInt(capacity) = capacity_expression else {
                return Err(self.error("static channel capacity"));
            };
            let storage = self.id();
            let queue = self.id();
            let items = self.id();
            let slot = self.id();
            let drop = if payload.managed() {
                format!("{prefix}_drop")
            } else {
                "NULL".into()
            };
            self.write(format!("static SkChannel {storage}; static StaticQueue_t {queue}; static SkUnicodeStaticSlot {slot} = SK_UNICODE_STATIC_SLOT_INITIALIZER; static uint8_t {items}[{capacity} * sizeof({})]; int {error}=0; {result}=sk_unicode_channel_create_static_typed(&{slot},&{storage},&{queue},{items},{code},sizeof({}),{drop},&{error});",payload.c(),payload.c()));
        } else {
            self.write(format!(
                "int {error}=0; {result} = {prefix}_create({code},&{error});"
            ));
        }
        self.write(format!("if (!{result}) {{ sk_unicode_failure = (SkUnicodeFailure){{SK_UNICODE_FAILURE_CHANNEL_FATAL,{error}}};"));
        self.propagate_failure();
        self.write("}");
        Ok(Value {
            ty,
            code: result,
            owned: true,
            literal: false,
        })
    }
    pub(super) fn typed_channel_method(
        &mut self,
        channel: Variable,
        method: &str,
        args: &[Expression],
    ) -> Result<Value, String> {
        let payload = channel.ty.channel_payload().unwrap();
        let prefix = self.channel_prefix(payload);
        match method {
            "close" => Ok(self.scalar(Type::Bool, format!("sk_channel_close({})", channel.code))),
            "send" | "send_for" | "try_send" => {
                let value = self.expression_as(&args[0], Some(payload))?;
                if value.ty != payload {
                    return Err(self.error("channel payload mismatch"));
                }
                let snapshot = if payload.managed() {
                    self.temporary_type(payload, "NULL")
                } else {
                    value.code.clone()
                };
                let result = if method == "try_send" {
                    Some(self.scalar(Type::Bool, "false".into()))
                } else {
                    None
                };
                // Only managed payloads need a preflight before taking a snapshot.
                let preflight = method == "try_send" && payload.managed();
                if preflight {
                    self.write(format!(
                        "if (sk_channel_payload_can_try_send({})) {{",
                        channel.code
                    ));
                }
                if let Some(result) = result {
                    if payload.managed() {
                        let operation = payload.helper(if value.owned { "take" } else { "copy" });
                        let extra = if matches!(payload, Type::Record(_)) {
                            ""
                        } else {
                            ",NULL"
                        };
                        self.write(format!("if ({operation}(&{snapshot},&({}){extra})) {{ {} = {prefix}_try_send({},&{snapshot}); }}",value.code,result.code,channel.code));
                    } else {
                        self.write(format!(
                            "{} = {prefix}_try_send({},&{snapshot});",
                            result.code, channel.code
                        ));
                    }
                    if preflight {
                        self.write("}");
                    }
                    return Ok(result);
                }
                if payload.managed() {
                    self.assign_managed(&snapshot, &value, value.owned);
                }
                let timeout = if method == "send_for" {
                    self.channel_timeout(&args[1])?
                } else {
                    "-1".into()
                };
                self.require_channel(format!(
                    "{prefix}_send({},&{snapshot},{timeout})",
                    channel.code
                ));
                Ok(Value {
                    ty: Type::Unit,
                    code: String::new(),
                    owned: false,
                    literal: false,
                })
            }
            "receive" | "receive_for" => {
                let timeout = if method == "receive_for" {
                    self.channel_timeout(&args[0])?
                } else {
                    "-1".into()
                };
                let result = if payload.managed() {
                    self.temporary_type(payload, "sk_mem_current()")
                } else {
                    self.scalar(payload, format!("({}){{0}}", payload.c())).code
                };
                self.require_channel(format!(
                    "{prefix}_receive({},&{result},{timeout})",
                    channel.code
                ));
                Ok(Value {
                    ty: payload,
                    code: result,
                    owned: payload.managed(),
                    literal: false,
                })
            }
            _ => Err(self.error("channel method")),
        }
    }
    fn channel_timeout(&mut self, expression: &Expression) -> Result<String, String> {
        let value = self.expression(expression)?;
        if value.ty != Type::Duration {
            return Err(self.error("non-Duration channel timeout"));
        }
        Ok(format!("{} < 0 ? 0 : {}", value.code, value.code))
    }
}
