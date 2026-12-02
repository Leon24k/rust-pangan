use std::time::Instant;

use laravel::config::Section;
use laravel::container::singleton;
use laravel::http::client::{self, Client, PendingRequest, Response};
use laravel::task;
use laravel::time::ExactDuration;
use laravel::time::civil::Date;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::config::pihps::Pihps;
use crate::models::{MarketType, Region};

/// Bank Indonesia's PIHPS price tables, spaced at least `request_delay` apart...
pub struct PihpsClient {
    http: Client,
    base_url: String,
    request_delay: ExactDuration,
    last_request: Mutex<Option<Instant>>,
}

pub struct GridResponse {
    pub status: u16,
    pub body: String,
}

#[derive(Debug, Deserialize)]
pub struct Place {
    pub id: i64,
    pub name: String,
}

/// An entry of `GetRefCommodityAndCategory`: a category (`cat_N`) or a commodity (`com_N`).
#[derive(Debug, Deserialize)]
pub struct CommodityEntry {
    pub id: String,
    pub name: String,
    pub cat_id: Option<String>,
    pub denomination: String,
    pub sort: i32,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: Vec<T>,
}

#[singleton]
async fn pihps_client(config: Section<Pihps>) -> laravel::Result<PihpsClient> {
    Ok(PihpsClient {
        http: Client::new().timeout(*config.timeout).user_agent(&config.user_agent),
        base_url: config.base_url.trim_end_matches('/').to_owned(),
        request_delay: config.request_delay,
        last_request: Mutex::new(None),
    })
}

impl PihpsClient {
    pub async fn provinces(&self) -> laravel::Result<Vec<Place>> {
        self.reference(self.http.get(self.url("GetRefProvince"))).await
    }

    pub async fn regencies(&self, province_id: i64) -> laravel::Result<Vec<Place>> {
        let request = self.http.get(self.url("GetRefRegency")).query([
            ("price_type_id", "1".to_owned()),
            ("ref_prov_id", province_id.to_string()),
        ]);

        self.reference(request).await
    }

    pub async fn commodities(&self) -> laravel::Result<Vec<CommodityEntry>> {
        self.reference(self.http.get(self.url("GetRefCommodityAndCategory")))
            .await
    }

    /// Fetches one regency's daily prices for every commodity, returning the raw reply.
    pub async fn grid(
        &self,
        region: &Region,
        market_type: MarketType,
        start: Date,
        end: Date,
    ) -> laravel::Result<GridResponse> {
        let request = self.http.get(self.url("GetGridDataDaerah")).query([
            ("price_type_id", market_type.code().to_string()),
            ("comcat_id", String::new()),
            ("province_id", region.province_id.to_string()),
            ("regency_id", region.id.to_string()),
            ("market_id", String::new()),
            ("tipe_laporan", "1".to_owned()),
            ("start_date", start.to_string()),
            ("end_date", end.to_string()),
        ]);

        let response = self.send(request).await?;

        Ok(GridResponse {
            status: response.status().as_u16(),
            body: response.text().into_owned(),
        })
    }

    async fn reference<T: serde::de::DeserializeOwned>(&self, request: PendingRequest) -> laravel::Result<Vec<T>> {
        let response = self.send(request.ensure_successful()).await?;

        Ok(response.json::<Envelope<T>>()?.data)
    }

    async fn send(&self, request: PendingRequest) -> Result<Response, client::Error> {
        let mut last_request = self.last_request.lock().await;

        if let Some(elapsed) = last_request.map(|at| at.elapsed())
            && elapsed < *self.request_delay
        {
            task::sleep(*self.request_delay - elapsed).await;
        }

        let response = request.await;
        *last_request = Some(Instant::now());

        response
    }

    fn url(&self, endpoint: &str) -> String {
        format!("{}/{endpoint}", self.base_url)
    }
}
