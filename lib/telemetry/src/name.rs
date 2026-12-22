use std::any::type_name;
use std::fmt::{self, Display, Formatter};
use std::marker::PhantomData;

/// The name of a span about the type `T`: a prefix, then the type's name
/// without its module paths.
///
/// `tracing` fixes a span's name where it is written, so code generic over
/// `T` gives it in the field `otel.name`, which the exporter prefers:
/// `fields(otel.name = %SpanName::<F>::new("SQL-Transaction:"))`. Nothing is
/// formatted while no subscriber takes the span.
pub struct SpanName<T: ?Sized> {
    prefix: &'static str,
    of: PhantomData<fn() -> *const T>,
}

impl<T: ?Sized> SpanName<T> {
    pub const fn new(prefix: &'static str) -> Self {
        Self {
            prefix,
            of: PhantomData,
        }
    }
}

impl<T: ?Sized> Display for SpanName<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.prefix)?;
        // `a::b::Flow<a::c::Op>`: each run of a path ends at a delimiter,
        // and only its last segment is kept.
        for part in type_name::<T>().split_inclusive(['<', '>', ',', ' ', '(', ')', '&']) {
            f.write_str(part.rsplit("::").next().unwrap_or(part))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flow<T>(PhantomData<T>);
    struct Op;

    #[test]
    fn module_paths_are_left_out_at_every_depth() {
        assert_eq!(SpanName::<Op>::new("SQL:").to_string(), "SQL:Op");
        assert_eq!(
            SpanName::<Flow<(Op, Option<Op>)>>::new("T:").to_string(),
            "T:Flow<(Op, Option<Op>)>"
        );
    }
}
