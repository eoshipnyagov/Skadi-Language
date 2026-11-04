//! Plan Unicode reader frames from actual guard emissions, not expression size.
use super::*;
use std::fmt::Write;

impl Lowerer {
    pub(super) fn begin_frame(&mut self) {
        self.temps.clear();
        if self.interrupt_context {
            self.frame = None;
            return;
        }
        let frame = self.id();
        self.write(format!("/* SK-GUARD-FRAME {frame} */"));
        self.guard_counts.insert(frame.clone(), 0);
        self.frame = Some(frame);
    }

    pub(super) fn guard_read(&mut self, ty: Type, code: &str) -> String {
        let frame = self.frame.as_ref().expect("Unicode reader outside a frame");
        *self.guard_counts.get_mut(frame).unwrap() += 1;
        match ty {
            Type::Text => format!("sk_unicode_argument_guard(sk_unicode_argument(({code}).value))"),
            Type::Path => format!("sk_unicode_path_guard(sk_unicode_path_argument({code}))"),
            _ => unreachable!("only Text and Path register Unicode reader guards"),
        }
    }

    pub(super) fn defer_frame(&mut self) {
        if let Some(frame) = self.frame.take() {
            self.cleanup
                .last_mut()
                .unwrap()
                .push(format!("sk_temp_end(&{frame});"));
        }
    }
}

pub(super) fn finalize(output: &str, counts: &HashMap<String, usize>) -> String {
    // Failure paths can be emitted before the first guard of their frame.
    // Resolve both declarations and cleanup only after all sites are known.
    let mut result = String::with_capacity(output.len());
    for line in output.split_inclusive('\n') {
        if let Some(frame) = line
            .strip_prefix("/* SK-GUARD-FRAME ")
            .and_then(|rest| rest.strip_suffix(" */\n"))
        {
            let capacity = counts[frame];
            if capacity > 0 {
                writeln!(
                    result,
                    "SkTempFrame {frame}; SkTempEntry {frame}_entries[{capacity}]; sk_temp_begin(&{frame}, {frame}_entries, {capacity});"
                )
                .unwrap();
            }
        } else if !line
            .strip_prefix("sk_temp_end(&")
            .and_then(|rest| rest.strip_suffix(");\n"))
            .is_some_and(|frame| counts[frame] == 0)
        {
            result.push_str(line);
        }
    }
    result
}
