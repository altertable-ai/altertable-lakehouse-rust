use altertable_lakehouse::{AltertableClient, QueryLogResponse};
use serde_json::json;
use wiremock::matchers::{basic_auth, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn query_log() -> serde_json::Value {
    json!({
        "uuid": "03dc0291-ca25-439b-ab3c-4d76b6cd0892",
        "start_time": "2026-10-21T12:47:00.38332771Z",
        "end_time": null,
        "duration_ms": null,
        "query": "SELECT 1",
        "client_interface": "HTTP",
        "visible": true,
        "session_id": "01a15e80-2126-72b1-9293-3ad1199ea0b2",
        "stats": null,
        "error": null,
        "requested_by": null,
        "user_agent": null
    })
}

#[tokio::test]
async fn current_running_query_decodes_flat_progress() {
    let server = MockServer::start().await;
    let mut body = query_log();
    body["percentage"] = json!(30.001_622_776_575_903);
    body["rows_processed"] = json!(30_000_872);
    body["total_rows"] = json!(99_997_499);
    Mock::given(method("GET"))
        .and(path("/query/03dc0291-ca25-439b-ab3c-4d76b6cd0892"))
        .and(basic_auth("user", "pass"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&body))
        .expect(1)
        .mount(&server)
        .await;
    let client = AltertableClient::builder()
        .credentials("user", "pass")
        .base_url(server.uri())
        .build()
        .unwrap();
    let response = client
        .get_query("03dc0291-ca25-439b-ab3c-4d76b6cd0892")
        .await
        .expect("current HTTP query logs must decode");
    let progress = response.progress.as_ref().expect("running query estimate");
    assert_eq!(progress.percentage, 30.001_622_776_575_903);
    assert_eq!(progress.rows_processed, 30_000_872);
    assert_eq!(progress.total_rows, 99_997_499);
    assert_eq!(serde_json::to_value(response).unwrap(), body);
}

#[tokio::test]
async fn finished_query_has_no_progress_estimate() {
    let server = MockServer::start().await;
    let mut body = query_log();
    body["end_time"] = json!("2026-10-21T12:47:01Z");
    body["duration_ms"] = json!(617);
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .expect(1)
        .mount(&server)
        .await;
    let client = AltertableClient::builder()
        .credentials("user", "pass")
        .base_url(server.uri())
        .build()
        .unwrap();
    let response = client
        .get_query("03dc0291-ca25-439b-ab3c-4d76b6cd0892")
        .await
        .unwrap();
    assert_eq!(response.log.duration_ms, Some(617));
    assert!(response.progress.is_none());
    let serialized = serde_json::to_value(response).unwrap();
    for key in ["progress", "percentage", "rows_processed", "total_rows"] {
        assert!(serialized.get(key).is_none(), "unexpected {key}");
    }
}

#[test]
fn legacy_session_kind_remains_supported() {
    let mut body = query_log();
    body["client_interface"] = json!("HttpQuery");
    let response: QueryLogResponse = serde_json::from_value(body).unwrap();
    assert!(response.progress.is_none());
    assert_eq!(
        serde_json::to_value(response).unwrap()["client_interface"],
        "HttpQuery"
    );
}
