use super::*;

impl Lowerer {
    pub(super) fn memory_statement(&mut self, statement: &Statement) -> Result<bool, String> {
        let Statement::MemoryDecl {
            name,
            size,
            kind,
            allow_grow,
            allow_drop,
            on_error,
            ..
        } = statement
        else {
            return Ok(false);
        };
        let local = self.id();
        let storage = self.id();
        self.write(format!(
            "SkMemoryRegion {storage} = {{0}}; SkMemoryRegion *{local} = &{storage};"
        ));
        self.cleanup
            .last_mut()
            .unwrap()
            .push(format!("sk_mem_region_destroy({local});"));
        let buffer = if *kind == MemoryKind::Static {
            let Expression::LiteralByteSize { bytes, .. } = size.as_ref() else {
                return Err(self.error("nonliteral static Memory capacity"));
            };
            let buffer = self.id();
            // The shared allocator writes aligned headers into this storage.
            self.write(format!("static union {{ SkMemoryAlignment alignment; unsigned char data[{bytes}]; }} {buffer};"));
            Some(format!("{buffer}.data"))
        } else {
            None
        };
        if let Some(handler) = on_error {
            self.recovery_attempt(statement, handler, |lower| {
                lower.memory_init(
                    &local,
                    size,
                    *kind,
                    *allow_grow,
                    *allow_drop,
                    buffer.as_deref(),
                )
            })?;
        } else {
            self.begin(statement);
            self.memory_init(
                &local,
                size,
                *kind,
                *allow_grow,
                *allow_drop,
                buffer.as_deref(),
            )?;
            self.end();
        }
        self.bind(
            name,
            Variable {
                ty: Type::Memory,
                code: local,
                external: false,
            },
        );
        Ok(true)
    }

    fn memory_init(
        &mut self,
        local: &str,
        size: &Expression,
        kind: MemoryKind,
        grow: bool,
        drop: bool,
        buffer: Option<&str>,
    ) -> Result<(), String> {
        let capacity = self.expression(size)?;
        if capacity.ty != Type::ByteSize {
            return Err(self.error("non-ByteSize Memory capacity"));
        }
        let bytes = &capacity.code;
        let initialize = match kind {
            MemoryKind::Dynamic => {
                format!("sk_mem_region_init({local},(size_t){bytes},{grow},{drop})")
            }
            MemoryKind::Child => {
                format!("sk_mem_region_init_child({local},sk_mem_current(),(size_t){bytes},{drop})")
            }
            MemoryKind::Static => format!(
                "sk_mem_region_init_external({local},{},(size_t){bytes},false,false,{drop})",
                buffer.unwrap()
            ),
        };
        self.require(format!(
            "{bytes} > 0 && (uint64_t){bytes} <= SIZE_MAX && {initialize}"
        ));
        Ok(())
    }
}
