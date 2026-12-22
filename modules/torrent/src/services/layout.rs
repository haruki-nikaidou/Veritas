//! How the torrent list shows for each member: the columns shown, in order,
//! and their widths. The web app names the columns; Veritas only keeps them.

use crate::entities::db::table_layout::{
    GetTableLayout, TableLayoutEntity, UpsertTableLayout, Widths,
};
use crate::error::Error;
use crate::services::BaseGuard;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use rebac::Subject;
use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

const MAX_COLUMNS: usize = 64;
const MAX_WIDTHS: usize = 64;
const KEY_CHARS: RangeInclusive<usize> = 1..=32;
/// CSS pixels.
const WIDTHS: RangeInclusive<u32> = 32..=4000;

/// Reads and replaces the calling member's layout.
#[derive(Clone)]
pub struct LayoutService {
    db: Db<PgSource, ReadWrite>,
}

impl LayoutService {
    pub const fn new(db: Db<PgSource, ReadWrite>) -> Self {
        Self { db }
    }
}

/// A layout, checked: at most 64 columns without duplicates, at most 64
/// widths of 32 to 4000 pixels, and every key 1 to 32 characters of `a-z`,
/// `0-9` and `_`. Only [`TableLayout::parse`] makes one, and only checked
/// layouts are stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableLayout {
    columns: Vec<String>,
    widths: Widths,
}

/// A column key: 1 to 32 characters of `a-z`, `0-9` and `_`.
fn is_key(key: &str) -> bool {
    KEY_CHARS.contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl TableLayout {
    /// `InvalidInput` for a layout out of the bounds [`TableLayout`] states.
    /// A width may name a column that is not shown.
    pub fn parse(
        columns: Vec<String>,
        widths: impl IntoIterator<Item = (String, u32)>,
    ) -> Result<Self, Error> {
        let widths: Widths = widths.into_iter().collect();
        let mut seen = BTreeSet::new();
        let valid = columns.len() <= MAX_COLUMNS
            && columns
                .iter()
                .all(|column| is_key(column) && seen.insert(column.as_str()))
            && widths.len() <= MAX_WIDTHS
            && widths
                .iter()
                .all(|(column, width)| is_key(column) && WIDTHS.contains(width));
        if !valid {
            return Err(base::Error::InvalidInput.into());
        }
        Ok(Self { columns, widths })
    }

    /// The columns shown, in order, and the widths by column key.
    pub fn into_parts(self) -> (Vec<String>, Widths) {
        (self.columns, self.widths)
    }
}

/// The calling member; `InvalidInput` for a service account, which has no
/// layout.
fn member(guard: &BaseGuard) -> Result<MemberId, Error> {
    match guard.subject().caller.subject() {
        Subject::Member(id) => Ok(MemberId(id)),
        Subject::ServiceAccount(_) => Err(base::Error::InvalidInput.into()),
    }
}

/// The calling member's layout; `None` when they never saved one.
pub struct GetLayout {
    pub guard: BaseGuard,
}

impl Processor<GetLayout> for LayoutService {
    type Output = Option<TableLayout>;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetLayout", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetLayout) -> Result<Option<TableLayout>, Error> {
        let member_id = member(&input.guard)?;
        let row = self.db.process(GetTableLayout { member_id }).await?;
        Ok(row.map(|row: TableLayoutEntity| TableLayout {
            columns: row.columns,
            widths: row.widths.0,
        }))
    }
}

/// Replace the calling member's layout.
pub struct SetLayout {
    pub guard: BaseGuard,
    pub layout: TableLayout,
}

impl Processor<SetLayout> for LayoutService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:SetLayout", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetLayout) -> Result<(), Error> {
        let member_id = member(&input.guard)?;
        let TableLayout { columns, widths } = input.layout;
        self.db
            .process(UpsertTableLayout {
                member_id,
                columns,
                widths,
            })
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(columns: &[&str], widths: &[(&str, u32)]) -> Result<TableLayout, Error> {
        TableLayout::parse(
            columns.iter().map(|&column| column.to_owned()).collect(),
            widths
                .iter()
                .map(|&(column, width)| (column.to_owned(), width)),
        )
    }

    #[test]
    fn a_layout_within_bounds_is_kept_as_given() {
        let layout = parse(
            &["name", "size", "dl_speed_2"],
            &[("name", 32), ("eta", 4000)],
        )
        .unwrap();
        let (columns, widths) = layout.into_parts();
        assert_eq!(columns, ["name", "size", "dl_speed_2"]);
        assert_eq!(
            widths.into_iter().collect::<Vec<_>>(),
            [("eta".to_owned(), 4000), ("name".to_owned(), 32)]
        );
        assert!(parse(&[], &[]).is_ok());
    }

    #[test]
    fn keys_are_1_to_32_characters_of_lowercase_digits_and_underscores() {
        let longest = "a".repeat(32);
        assert!(parse(&[&longest], &[(&longest, 100)]).is_ok());
        let too_long = "a".repeat(33);
        for key in ["", "Name", "dl-speed", "naïve", "a b", too_long.as_str()] {
            assert!(parse(&[key], &[]).is_err(), "{key:?}");
            assert!(parse(&[], &[(key, 100)]).is_err(), "{key:?}");
        }
    }

    #[test]
    fn columns_are_at_most_64_without_duplicates() {
        let keys: Vec<String> = (0..65).map(|i| format!("c{i}")).collect();
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        assert!(parse(&keys[..64], &[]).is_ok());
        assert!(parse(&keys, &[]).is_err());
        assert!(parse(&["name", "size", "name"], &[]).is_err());
    }

    #[test]
    fn widths_are_at_most_64_of_32_to_4000_pixels() {
        let keys: Vec<String> = (0..65).map(|i| format!("c{i}")).collect();
        let widths: Vec<(&str, u32)> = keys.iter().map(|key| (key.as_str(), 100)).collect();
        assert!(parse(&[], &widths[..64]).is_ok());
        assert!(parse(&[], &widths).is_err());
        for (width, accepted) in [(31, false), (32, true), (4000, true), (4001, false)] {
            assert_eq!(parse(&[], &[("name", width)]).is_ok(), accepted, "{width}");
        }
    }
}
