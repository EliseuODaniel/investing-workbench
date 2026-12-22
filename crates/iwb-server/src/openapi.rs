use utoipa::OpenApi;

use iwb_domain::common::ApiErrorBody;
use iwb_domain::readiness::{ReadinessCheck, ReadinessStatus, SystemStatusSnapshot};

use crate::routes::assistant::{CreateThreadRequest, StartTurnRequest};
use crate::routes::fixed_income::{
    GrossUpApiRequest, GrossUpApiResponse, GrossUpInstrumentRow, MarkToMarketAssetImpact,
    MarkToMarketStressApiRequest, MarkToMarketStressApiResponse,
};
use crate::routes::{assistant, fixed_income, investments, system, HealthLiveResponse};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Investing Workbench v2 API",
        version = "2.0.0-alpha.1",
        description = "Local-first quantitative research, Brazilian fixed income, and AI-assisted investment analysis API powered by Rust."
    ),
    paths(
        system::health_live,
        system::system_status,
        system::system_metrics,
        system::openapi_json,
        system::list_configs,
        investments::get_catalog,
        investments::compare_investments,
        fixed_income::gross_up,
        fixed_income::mark_to_market_stress,
        assistant::assistant_status,
        assistant::start_turn,
    ),
    components(
        schemas(
            HealthLiveResponse,
            SystemStatusSnapshot,
            ReadinessStatus,
            ReadinessCheck,
            ApiErrorBody,
            GrossUpApiRequest,
            GrossUpInstrumentRow,
            GrossUpApiResponse,
            MarkToMarketStressApiRequest,
            MarkToMarketAssetImpact,
            MarkToMarketStressApiResponse,
            CreateThreadRequest,
            StartTurnRequest,
        )
    ),
    tags(
        (name = "system", description = "Liveness, readiness, metrics, configs, and OpenAPI contract endpoints"),
        (name = "investments", description = "Curated B3 catalog, equal cash-flow comparisons, and rankings"),
        (name = "fixed_income", description = "Brazilian Fixed Income Gross-Up and Mark-to-Market stress simulators"),
        (name = "assistant", description = "Adro Diamond bridge and Cloud API financial research assistant")
    )
)]
pub struct ApiDoc;

pub fn openapi_document() -> utoipa::openapi::OpenApi {
    ApiDoc::openapi()
}
