//! Example: Payment authorization and domestic label creation.
//!
//! Run with:
//! `USPS_CLIENT_ID=... USPS_CLIENT_SECRET=... cargo run --example label_workflow`

use std::env;

use usps_v3_sdk::labels::{
    DomesticLabelRequest, LabelAddress, LabelImageInfo, LabelImageType, LabelPackageDescription,
};
use usps_v3_sdk::payments::{PaymentAuthorizationRequest, PaymentRole};
use usps_v3_sdk::{Environment, UspsClient};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client_id = env::var("USPS_CLIENT_ID")?;
    let client_secret = env::var("USPS_CLIENT_SECRET")?;

    let client = UspsClient::builder(client_id, client_secret)
        .environment(Environment::Sandbox)
        .build()?;

    let pay_auth = client
        .payments()
        .authorize(&PaymentAuthorizationRequest {
            roles: vec![PaymentRole {
                role_name: "PAYER".to_owned(),
                crid: "00000000".to_owned(),
                mid: "000000000".to_owned(),
                manifest_mid: None,
                account_type: "EPS".to_owned(),
                account_number: "00000000".to_owned(),
                permit_zip_code: None,
            }],
        })
        .await?;

    let req = DomesticLabelRequest {
        image_info: Some(LabelImageInfo {
            image_type: LabelImageType::Pdf,
            label_type: "4X6LABEL".to_owned(),
        }),
        to_address: LabelAddress {
            first_name: Some("Alice".to_owned()),
            last_name: Some("Smith".to_owned()),
            firm: None,
            street_address: "1600 Pennsylvania Ave NW".to_owned(),
            secondary_address: None,
            city: "Washington".to_owned(),
            state: Some("DC".to_owned()),
            zip_code: Some("20500".to_owned()),
            postal_code: None,
            country_code: None,
        },
        from_address: LabelAddress {
            first_name: Some("Bob".to_owned()),
            last_name: Some("Jones".to_owned()),
            firm: None,
            street_address: "350 5th Ave".to_owned(),
            secondary_address: None,
            city: "New York".to_owned(),
            state: Some("NY".to_owned()),
            zip_code: Some("10118".to_owned()),
            postal_code: None,
            country_code: None,
        },
        package_description: LabelPackageDescription {
            mail_class: "PRIORITY_MAIL".to_owned(),
            rate_indicator: "SP".to_owned(),
            processing_category: "MACHINABLE".to_owned(),
            weight: 1.5,
            length: 10.0,
            width: 6.0,
            height: 4.0,
            mailing_date: None,
        },
    };

    let label = client
        .labels()
        .create_domestic(&pay_auth.payment_authorization_token, &req)
        .await?;
    println!("Tracking number: {:?}", label.tracking_number);

    Ok(())
}
