//! PostgreSQL entities and queries: one submodule per table of the
//! `bookkeeping` schema, and the role this module seeds in `membership`'s.

/// A Rust enum for a `text` column restricted by `CHECK (... IN ...)`, with
/// `as_str()`, `from_text()` and `Type` / `Encode` / `Decode` for `Postgres`
/// delegating to `&str`. Decoding an unknown value fails with a message
/// naming the column.
macro_rules! text_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident ($column:literal) {
            $($(#[$variant_meta:meta])* $variant:ident = $text:literal),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$variant_meta])* $variant),+
        }

        impl $name {
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }

            /// The variant whose text is `text`, if any.
            pub fn from_text(text: &str) -> Option<Self> {
                match text {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl sqlx::Type<sqlx::Postgres> for $name {
            fn type_info() -> sqlx::postgres::PgTypeInfo {
                <&str as sqlx::Type<sqlx::Postgres>>::type_info()
            }

            fn compatible(ty: &sqlx::postgres::PgTypeInfo) -> bool {
                <&str as sqlx::Type<sqlx::Postgres>>::compatible(ty)
            }
        }

        impl sqlx::Encode<'_, sqlx::Postgres> for $name {
            fn encode_by_ref(
                &self,
                buf: &mut sqlx::postgres::PgArgumentBuffer,
            ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
                <&str as sqlx::Encode<sqlx::Postgres>>::encode(self.as_str(), buf)
            }
        }

        impl<'r> sqlx::Decode<'r, sqlx::Postgres> for $name {
            fn decode(
                value: sqlx::postgres::PgValueRef<'r>,
            ) -> Result<Self, sqlx::error::BoxDynError> {
                let text = <&str as sqlx::Decode<sqlx::Postgres>>::decode(value)?;
                Self::from_text(text)
                    .ok_or_else(|| format!(concat!("unknown ", $column, " {:?}"), text).into())
            }
        }
    };
}

pub mod account;
pub mod category;
pub mod currency;
pub mod institution;
pub mod investment;
pub mod recurring_payment;
pub mod share_link;
pub mod spend_role;
pub mod transaction;
