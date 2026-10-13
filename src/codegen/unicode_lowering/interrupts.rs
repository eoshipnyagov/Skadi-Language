use super::*;

fn captures(statements: &[Statement], out: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Statement::ExpressionStatement { expr, .. } => {
                if let Expression::Call { name, .. } = expr.as_ref()
                    && let Some((receiver, "try_send")) = name.rsplit_once('.')
                    && !out.iter().any(|name| name == receiver)
                {
                    out.push(receiver.into());
                }
            }
            Statement::IfStatement {
                then_block,
                else_block,
                ..
            } => {
                captures(&then_block.statements, out);
                if let Some(block) = else_block {
                    captures(&block.statements, out);
                }
            }
            Statement::WhenBlock {
                cases, else_block, ..
            } => {
                for (_, block) in cases {
                    captures(&block.statements, out);
                }
                if let Some(block) = else_block {
                    captures(&block.statements, out);
                }
            }
            Statement::WhileLoop { body, .. }
            | Statement::ForLoop { body, .. }
            | Statement::LoopStatement { body, .. } => captures(&body.statements, out),
            _ => {}
        }
    }
}

impl Lowerer {
    pub(super) fn interrupt_call(
        &mut self,
        name: &str,
        args: &[Expression],
    ) -> Result<Option<Value>, String> {
        if name == "interrupts.gpio" {
            self.needs_interrupts = true;
            let pin = self.expression(&args[0])?;
            let (
                Expression::MemberAccess { field: edge, .. },
                Expression::MemberAccess { field: pull, .. },
            ) = (&args[1], &args[2])
            else {
                return Err(self.error("GPIO edge/pull constants"));
            };
            let code = if pin.ty.numeric_unsigned() {
                format!("({0}>INT64_MAX?INT64_C(-1):(int64_t){0})", pin.code)
            } else {
                pin.code
            };
            let result = self.temporary_type(Type::Interrupt, "NULL");
            self.write(format!(
                "{result}=sk_interrupt_gpio({code},InterruptEdge_{edge},GpioPull_{pull});"
            ));
            return Ok(Some(Value {
                ty: Type::Interrupt,
                code: result,
                owned: true,
                literal: false,
            }));
        }
        if name == "interrupts.periodic" {
            self.needs_interrupts = true;
            let period = self.expression(&args[0])?;
            if period.ty != Type::Duration {
                return Err(self.error("interrupt period type"));
            }
            let result = self.temporary_type(Type::Interrupt, "NULL");
            self.write(format!(
                "{result} = sk_interrupt_periodic({});",
                period.code
            ));
            return Ok(Some(Value {
                ty: Type::Interrupt,
                code: result,
                owned: true,
                literal: false,
            }));
        }
        if self.interrupt_context
            && let Some((receiver, "try_send")) = name.rsplit_once('.')
        {
            let channel = self.place(receiver)?;
            let payload = channel
                .ty
                .channel_payload()
                .ok_or_else(|| self.error("ISR channel type"))?;
            let value = self.expression_as(&args[0], Some(payload))?;
            if value.ty != payload || payload.managed() || payload.linear() {
                return Err(self.error("ISR requires fixed payload"));
            }
            return Ok(Some(self.scalar(
                Type::Bool,
                format!(
                    "sk_channel_try_send_raw({},&({}))",
                    channel.code, value.code
                ),
            )));
        }
        Ok(None)
    }

    pub(super) fn interrupt_statement(&mut self, statement: &Statement) -> Result<bool, String> {
        let Statement::OnBlock {
            trigger,
            target: Some(target),
            body,
            ..
        } = statement
        else {
            return Ok(false);
        };
        if trigger != "interrupt" {
            return Ok(false);
        }
        self.needs_interrupts = true;
        let interrupt = self.variable(target)?;
        if interrupt.ty != Type::Interrupt {
            return Err(self.error("interrupt target type"));
        }
        self.write(format!(
            "if({}->started) sk_interrupt_panic(\"invalid or duplicate interrupt binding\");",
            interrupt.code
        ));
        let mut names = Vec::new();
        captures(&body.statements, &mut names);
        let id = self.id();
        let context = format!("{id}_context");
        let handler = format!("{id}_handler");
        let release = format!("{id}_release");
        let variables = names
            .iter()
            .map(|name| self.place(name))
            .collect::<Result<Vec<_>, _>>()?;
        self.interrupt_code.push_str("typedef struct {\n");
        for index in 0..names.len() {
            self.interrupt_code
                .push_str(&format!("SkChannel *channel_{index};\n"));
        }
        if names.is_empty() {
            self.interrupt_code.push_str("unsigned char unused;\n");
        }
        self.interrupt_code.push_str(&format!(
            "}} {context};\nstatic void {release}(void *opaque) {{ {context} *context=opaque;\n"
        ));
        for index in 0..names.len() {
            self.interrupt_code
                .push_str(&format!("sk_channel_destroy(context->channel_{index});\n"));
        }
        self.interrupt_code.push_str("free(context);\n}\n");
        let output = std::mem::take(&mut self.output);
        let scopes = std::mem::take(&mut self.scopes);
        let cleanup = std::mem::take(&mut self.cleanup);
        self.scopes.push(HashMap::new());
        self.cleanup.push(Vec::new());
        self.interrupt_context = true;
        self.write(format!(
            "static void SK_INTERRUPT_ATTR {handler}(void *opaque) {{ {context} *context=opaque;"
        ));
        for (index, (name, variable)) in names.iter().zip(&variables).enumerate() {
            self.bind(
                name,
                Variable {
                    ty: variable.ty,
                    code: format!("context->channel_{index}"),
                    external: true,
                },
            );
        }
        self.block(&body.statements)?;
        self.write("}");
        self.interrupt_code
            .push_str(&std::mem::take(&mut self.output));
        self.output = output;
        self.scopes = scopes;
        self.cleanup = cleanup;
        self.interrupt_context = false;
        let owned = self.id();
        self.write(format!("{context} *{owned}=calloc(1,sizeof(*{owned}));"));
        self.require(format!("{owned} != NULL"));
        for (index, variable) in variables.iter().enumerate() {
            self.write(format!("if(!sk_channel_retain({})) {{ {release}({owned}); sk_interrupt_panic(\"channel capture failed\"); }} {owned}->channel_{index}={};",variable.code,variable.code));
        }
        self.write(format!(
            "{}->release_context={release}; sk_interrupt_bind({}, {handler}, {owned});",
            interrupt.code, interrupt.code
        ));
        Ok(true)
    }
}
