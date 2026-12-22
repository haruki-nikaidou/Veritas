//! `app.bookkeeping.api.CurrencyService`.

use super::convert::currency;
use crate::entities::db::currency::CurrencyCode;
use crate::services::currency::{
    CreateCurrency, CurrencyService, DeleteCurrency, ListCurrencies, SetBaseCurrency,
    SetCurrencyRate,
};
use crate::services::{Base, Control};
use crate::utils::money::parse_rate;
use crate::utils::text::currency_code;
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::bookkeeping::api::currency_service_server::CurrencyService as CurrencyApi;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use rust_decimal::Decimal;
use tonic::{Request, Response, Status};

/// The currencies over gRPC.
#[derive(Clone)]
pub struct CurrencyRpc {
    currencies: CurrencyService,
    resolver: PermissionResolver,
}

impl CurrencyRpc {
    pub const fn new(currencies: CurrencyService, resolver: PermissionResolver) -> Self {
        Self {
            currencies,
            resolver,
        }
    }
}

fn code(text: &str) -> Result<CurrencyCode, base::Error> {
    Ok(CurrencyCode(currency_code(text)?))
}

#[tonic::async_trait]
impl CurrencyApi for CurrencyRpc {
    #[tracing::instrument(name = "grpc:CurrencyService.ListCurrencies", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_currencies(
        &self,
        request: Request<pb::ListCurrenciesRequest>,
    ) -> Result<Response<pb::ListCurrenciesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let rows = self.currencies.process(ListCurrencies { guard }).await?;
        Ok(Response::new(pb::ListCurrenciesResponse {
            currencies: rows.into_iter().map(currency).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:CurrencyService.CreateCurrency", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_currency(
        &self,
        request: Request<pb::CreateCurrencyRequest>,
    ) -> Result<Response<pb::Currency>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let code = code(&body.code)?;
        let exponent = u8::try_from(body.exponent).map_err(|_| base::Error::InvalidInput)?;
        // The first currency's rate is ignored: it becomes the base.
        let rate = if body.rate.trim().is_empty() {
            Decimal::ONE
        } else {
            parse_rate(&body.rate)?
        };
        let guard = guard::<_, Control>(&self.resolver, caller, Organization).await?;
        let row = self
            .currencies
            .process(CreateCurrency {
                guard,
                code,
                exponent,
                rate,
            })
            .await?;
        Ok(Response::new(currency(row)))
    }

    #[tracing::instrument(name = "grpc:CurrencyService.SetCurrencyRate", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_currency_rate(
        &self,
        request: Request<pb::SetCurrencyRateRequest>,
    ) -> Result<Response<pb::Currency>, Status> {
        let caller = base::rpc::caller(&request)?;
        let code = code(&request.get_ref().code)?;
        let rate = parse_rate(&request.get_ref().rate)?;
        let guard = guard::<_, Control>(&self.resolver, caller, Organization).await?;
        let row = self
            .currencies
            .process(SetCurrencyRate { guard, code, rate })
            .await?;
        Ok(Response::new(currency(row)))
    }

    #[tracing::instrument(name = "grpc:CurrencyService.SetBaseCurrency", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_base_currency(
        &self,
        request: Request<pb::SetBaseCurrencyRequest>,
    ) -> Result<Response<pb::ListCurrenciesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let code = code(&request.get_ref().code)?;
        let guard = guard::<_, Control>(&self.resolver, caller, Organization).await?;
        let rows = self
            .currencies
            .process(SetBaseCurrency { guard, code })
            .await?;
        Ok(Response::new(pb::ListCurrenciesResponse {
            currencies: rows.into_iter().map(currency).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:CurrencyService.DeleteCurrency", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_currency(
        &self,
        request: Request<pb::DeleteCurrencyRequest>,
    ) -> Result<Response<pb::DeleteCurrencyResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let code = code(&request.get_ref().code)?;
        let guard = guard::<_, Control>(&self.resolver, caller, Organization).await?;
        self.currencies
            .process(DeleteCurrency { guard, code })
            .await?;
        Ok(Response::new(pb::DeleteCurrencyResponse {}))
    }
}
