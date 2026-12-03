//! Example: Address validation and domestic rate lookup.
//!
//! Run with:
//! `USPS_CLIENT_ID=... USPS_CLIENT_SECRET=... cargo run --example address_and_rates`

use std::env;

use usps_v3_sdk::addresses::AddressRequest;
use usps_v3_sdk::prices::DomesticRatesRequest;
use usps_v3_sdk::{Environment, UspsClient};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client_id = env::var("USPS_CLIENT_ID")?;
    let client_secret = env::var("USPS_CLIENT_SECRET")?;

    let client = UspsClient::builder(client_id, client_secret)
        .environment(Environment::Sandbox)
        .build()?;

    let addr = client
        .addresses()
        .validate_address(&AddressRequest::new("1600 Pennsylvania Ave NW").zip_code("20500"))
        .await?;
    println!("Standardized address: {:?}", addr.address);

    let rates = client
        .prices()
        .domestic_total_rates(&DomesticRatesRequest::new(
            "10001", "90210", 2.5, 10.0, 5.0, 3.0,
        ))
        .await?;
    println!("Rate options count: {}", rates.rate_options.len());

    Ok(())
}
