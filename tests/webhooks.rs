//! The webhook signature vectors of `cases.json`, and the edges of the verifier around them.

mod common;

use common::cases_file;
use prawnwire::webhooks::{verify_signature, verify_signature_with, VerifyOptions};

#[test]
fn every_vector_gives_its_verdict() {
    let file = cases_file();
    let vectors = file["webhookSignatureCases"]
        .as_array()
        .expect("webhookSignatureCases");
    let mut executed = 0;
    let mut failures = Vec::new();
    for vector in vectors {
        let options = VerifyOptions::new()
            .tolerance_seconds(
                vector["toleranceSeconds"]
                    .as_u64()
                    .expect("toleranceSeconds"),
            )
            .now(vector["now"].as_i64().expect("now"));
        let payload = vector["payload"].as_str().expect("payload");
        let (header, secret) = (
            vector["header"].as_str().expect("header"),
            vector["secret"].as_str().expect("secret"),
        );
        let expected = vector["valid"].as_bool().expect("valid");
        // The body may be given as text or as bytes: the verdict is the same.
        let as_text = verify_signature_with(payload, header, secret, &options);
        let as_bytes = verify_signature_with(payload.as_bytes(), header, secret, &options);
        executed += 1;
        if as_text != expected || as_bytes != expected {
            failures.push(format!(
                "{}: text {as_text}, bytes {as_bytes}, expected {expected}",
                vector["id"]
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(executed, vectors.len());
}

#[test]
fn the_default_clock_and_tolerance_reject_an_old_signature() {
    let file = cases_file();
    let vector = &file["webhookSignatureCases"][0];
    let (payload, header, secret) = (
        vector["payload"].as_str().expect("payload"),
        vector["header"].as_str().expect("header"),
        vector["secret"].as_str().expect("secret"),
    );
    // The vector is from 2025; against the real clock it is long expired.
    assert!(!verify_signature(payload, header, secret));
    // With a tolerance that spans the years since, it passes: only the age was wrong.
    assert!(verify_signature_with(
        payload,
        header,
        secret,
        &VerifyOptions::new().tolerance_seconds(u64::MAX)
    ));
}

#[test]
fn a_header_with_a_repeated_part_uses_the_first() {
    let file = cases_file();
    let vector = &file["webhookSignatureCases"][0];
    let (payload, header, secret) = (
        vector["payload"].as_str().expect("payload"),
        vector["header"].as_str().expect("header"),
        vector["secret"].as_str().expect("secret"),
    );
    let options = VerifyOptions::new().now(vector["now"].as_i64().expect("now"));
    assert!(verify_signature_with(
        payload,
        &format!("{header},v1=00"),
        secret,
        &options
    ));
    assert!(!verify_signature_with(
        payload,
        &format!("v1=00,{header}"),
        secret,
        &options
    ));
}
