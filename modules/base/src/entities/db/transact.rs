// The one place a `Transaction` is processed.
#![allow(clippy::disallowed_types)]

use kanau::processor::Processor;
use telemetry::SpanName;
use wakuwaku::entity::sqlx::transaction::{Transaction, TxError, TxFlow, TxOutput};

/// Run the transaction `flow` on `db`, in the span `SQL-Transaction:<flow>`.
///
/// Services use it for every transaction; `db.process(Transaction(flow))`
/// runs one no span shows. A flow that rolls back as planned is no error of
/// the span.
#[tracing::instrument(
    name = "SQL-Transaction",
    skip_all,
    err,
    fields(otel.name = %SpanName::<F>::new("SQL-Transaction:"))
)]
pub async fn transact<D, F>(db: &D, flow: F) -> Result<TxOutput<F::Commit, F::Abort>, TxError>
where
    F: TxFlow,
    D: Processor<Transaction<F>, Output = TxOutput<F::Commit, F::Abort>, Error = TxError>,
{
    db.process(Transaction(flow)).await
}
