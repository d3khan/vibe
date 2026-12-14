//! Dev-only S3 admin against Neon Object Storage — pure Rust, no external CLI.
//! Reads AWS_ENDPOINT_URL_S3 / AWS_REGION / AWS_ACCESS_KEY_ID / AWS_SECRET_ACCESS_KEY from .env.
//! Never prints secrets.
//!
//! Usage:
//!   cargo run -p vibe-server --example s3_admin -- <bucket-name>
//! Lists buckets, creates <bucket-name> if missing, then put/get round-trips a test object.

use aws_sdk_s3::config::{Credentials, Region};
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::types::{BucketLocationConstraint, CreateBucketConfiguration};
use aws_sdk_s3::{Client, Config};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    let bucket = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "vibe-media".to_string());
    let endpoint = std::env::var("AWS_ENDPOINT_URL_S3")?;
    let region = std::env::var("AWS_REGION").unwrap_or_else(|_| "eu-central-1".to_string());
    let ak = std::env::var("AWS_ACCESS_KEY_ID")?;
    let sk = std::env::var("AWS_SECRET_ACCESS_KEY")?;

    let conf = Config::builder()
        .credentials_provider(Credentials::new(ak, sk, None, None, "neon"))
        .region(Region::new(region.clone()))
        .endpoint_url(endpoint)
        .force_path_style(true) // required: Neon Object Storage uses path-style addressing
        .build();
    let client = Client::from_conf(conf);

    let listed = client.list_buckets().send().await?;
    let names: Vec<String> = listed
        .buckets()
        .iter()
        .filter_map(|b| b.name().map(|s| s.to_string()))
        .collect();
    println!("buckets on this branch: {:?}", names);

    if !names.iter().any(|n| n == &bucket) {
        let mut req = client.create_bucket().bucket(&bucket);
        if region != "us-east-1" {
            req = req.create_bucket_configuration(
                CreateBucketConfiguration::builder()
                    .location_constraint(BucketLocationConstraint::from(region.as_str()))
                    .build(),
            );
        }
        match req.send().await {
            Ok(_) => println!("created bucket '{}'", bucket),
            Err(e) => println!("create_bucket error: {:?}", e),
        }
    } else {
        println!("bucket '{}' already exists", bucket);
    }

    let key = "test/hello-rust.txt";
    client
        .put_object()
        .bucket(&bucket)
        .key(key)
        .body(ByteStream::from_static(
            b"hello from pure rust + neon object storage",
        ))
        .send()
        .await?;
    println!("put s3://{}/{} ok", bucket, key);

    let obj = client.get_object().bucket(&bucket).key(key).send().await?;
    let bytes = obj.body.collect().await?.into_bytes();
    println!(
        "get s3://{}/{} -> {:?}",
        bucket,
        key,
        String::from_utf8_lossy(&bytes)
    );
    Ok(())
}
