use std::time::{Duration, Instant};

use gnd::{Backend, Client, ClientBuilder, EntityType, Error, GndId, IdStatus};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PERSON: &str = include_str!("fixtures/lobid/person_132539691.json");
const EVENT: &str = include_str!("fixtures/lobid/event_1186749938.json");

fn id(value: &str) -> GndId {
    value.parse().unwrap()
}

fn builder(server: &MockServer) -> ClientBuilder {
    Client::builder().base_url(Backend::Lobid, server.uri())
}

fn client(server: &MockServer) -> Client {
    builder(server).build().unwrap()
}

async fn mount(server: &MockServer, route: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(response)
        .mount(server)
        .await;
}

#[tokio::test]
async fn get_current_record() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(200).set_body_string(PERSON),
    )
    .await;

    let record = client(&server).get(&id("132539691")).await.unwrap();
    assert_eq!(record.id.as_str(), "132539691");
    assert_eq!(record.source, Backend::Lobid);
}

#[tokio::test]
async fn get_follows_merge_redirect() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/1188347497.json",
        ResponseTemplate::new(301).insert_header("Location", "/gnd/1186749938.json"),
    )
    .await;
    mount(
        &server,
        "/gnd/1186749938.json",
        ResponseTemplate::new(200).set_body_string(EVENT),
    )
    .await;

    let record = client(&server).get(&id("1188347497")).await.unwrap();
    assert_eq!(record.id.as_str(), "1186749938");
    assert!(record.was_merged_from(&id("1188347497")));
}

#[tokio::test]
async fn resolve_reports_merge_without_fetching_record() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/1188347497.json",
        ResponseTemplate::new(301).insert_header("Location", "/gnd/1186749938.json"),
    )
    .await;

    let status = client(&server).resolve(&id("1188347497")).await.unwrap();
    assert_eq!(
        status,
        IdStatus::Merged {
            into: id("1186749938")
        }
    );
}

#[tokio::test]
async fn resolve_current_id() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(200)).await;

    assert!(
        client(&server)
            .resolve(&id("132539691"))
            .await
            .unwrap()
            .is_current()
    );
}

#[tokio::test]
async fn resolve_missing_id() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/999999999.json", ResponseTemplate::new(404)).await;

    assert_eq!(
        client(&server).resolve(&id("999999999")).await.unwrap(),
        IdStatus::NotFound
    );
}

#[tokio::test]
async fn get_missing_id() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/999999999.json", ResponseTemplate::new(404)).await;

    assert!(matches!(
        client(&server).get(&id("999999999")).await.unwrap_err(),
        Error::NotFound(missing) if missing.as_str() == "999999999"
    ));
}

#[tokio::test]
async fn lobid_500_is_an_error_for_get() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(500)).await;

    assert!(matches!(
        client(&server).get(&id("132539691")).await.unwrap_err(),
        Error::Status(status) if status.as_u16() == 500
    ));
}

#[tokio::test]
async fn lobid_500_means_not_found_for_resolve() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(500)).await;

    assert_eq!(
        client(&server).resolve(&id("132539691")).await.unwrap(),
        IdStatus::NotFound
    );
}

#[tokio::test]
async fn refuses_cross_host_redirects() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(301)
            .insert_header("Location", "https://evil.example/gnd/132539691.json"),
    )
    .await;

    assert!(matches!(
        client(&server).get(&id("132539691")).await.unwrap_err(),
        Error::Redirect(_)
    ));
}

#[tokio::test]
async fn resolve_refuses_cross_host_redirects() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(301)
            .insert_header("Location", "https://evil.example/gnd/132539691.json"),
    )
    .await;

    assert!(matches!(
        client(&server).resolve(&id("132539691")).await.unwrap_err(),
        Error::Redirect(_)
    ));
}

#[tokio::test]
async fn bounds_redirect_chains() {
    let server = MockServer::start().await;
    for (from, to) in [
        ("111111111", "222222222"),
        ("222222222", "333333333"),
        ("333333333", "444444444"),
        ("444444444", "555555555"),
    ] {
        mount(
            &server,
            &format!("/gnd/{from}.json"),
            ResponseTemplate::new(301).insert_header("Location", format!("/gnd/{to}.json")),
        )
        .await;
    }

    assert!(matches!(
        client(&server).get(&id("111111111")).await.unwrap_err(),
        Error::TooManyRedirects(_)
    ));
}

#[tokio::test]
async fn resolve_final_follows_chain() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/111111111.json",
        ResponseTemplate::new(301).insert_header("Location", "/gnd/222222222.json"),
    )
    .await;
    mount(
        &server,
        "/gnd/222222222.json",
        ResponseTemplate::new(200).set_body_string(PERSON),
    )
    .await;

    // The body is not parsed by resolve_final, so any payload works.
    assert_eq!(
        client(&server)
            .resolve_final(&id("111111111"))
            .await
            .unwrap(),
        IdStatus::Current
    );
}

#[tokio::test]
async fn search_uses_lobid_query_parameters() {
    let server = MockServer::start().await;
    let body = format!(r#"{{"totalItems": 1, "member": [{PERSON}]}}"#);
    Mock::given(method("GET"))
        .and(path("/gnd/search"))
        .and(query_param("q", "Manske"))
        .and(query_param("size", "20"))
        .and(query_param("from", "5"))
        .and(query_param("filter", "type:DifferentiatedPerson"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(&server)
        .await;

    let result = client(&server)
        .search("Manske")
        .entity_type(EntityType::DifferentiatedPerson)
        .from(5)
        .size(20)
        .send()
        .await
        .unwrap();

    assert_eq!(result.total, 1);
    assert_eq!(result.records.len(), 1);
    assert_eq!(result.records[0].id.as_str(), "132539691");
}

#[tokio::test]
async fn search_applies_raw_filters() {
    let server = MockServer::start().await;
    let body = format!(r#"{{"totalItems": 1, "member": [{PERSON}]}}"#);
    mount(
        &server,
        "/gnd/search",
        ResponseTemplate::new(200).set_body_string(body),
    )
    .await;

    client(&server)
        .search("Manske")
        .filter("geographicAreaCode.id:XA-DE")
        .filter("professionOrOccupation.id:4131826-2")
        .send()
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    let request = requests.first().unwrap();
    let filters: Vec<String> = request
        .url
        .query_pairs()
        .filter(|(key, _)| key == "filter")
        .map(|(_, value)| value.into_owned())
        .collect();
    assert_eq!(
        filters,
        vec![
            "geographicAreaCode.id:XA-DE".to_owned(),
            "professionOrOccupation.id:4131826-2".to_owned()
        ]
    );
}

#[tokio::test]
async fn search_reports_http_errors() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/search", ResponseTemplate::new(503)).await;

    assert!(matches!(
        instant_retry_client(&server)
            .search("Manske")
            .send()
            .await
            .unwrap_err(),
        Error::Status(status) if status.as_u16() == 503
    ));
}

fn instant_retry_client(server: &MockServer) -> Client {
    builder(server).retry_delay(Duration::ZERO).build().unwrap()
}

#[tokio::test]
async fn retries_after_429() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gnd/132539691.json"))
        .respond_with(ResponseTemplate::new(429))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(200).set_body_string(PERSON),
    )
    .await;

    let record = instant_retry_client(&server)
        .get(&id("132539691"))
        .await
        .unwrap();
    assert_eq!(record.id.as_str(), "132539691");
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn respects_configured_max_retries() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(429)).await;

    let client = builder(&server)
        .max_retries(1)
        .retry_delay(Duration::ZERO)
        .build()
        .unwrap();

    assert!(matches!(
        client.get(&id("132539691")).await.unwrap_err(),
        Error::Status(status) if status.as_u16() == 429
    ));
    // One initial request plus one retry.
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn defaults_to_three_retries() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(429)).await;

    assert!(matches!(
        instant_retry_client(&server)
            .get(&id("132539691"))
            .await
            .unwrap_err(),
        Error::Status(status) if status.as_u16() == 429
    ));
    // One initial request plus three retries.
    assert_eq!(server.received_requests().await.unwrap().len(), 4);
}

#[tokio::test]
async fn zero_retries_disables_retrying() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(429)).await;

    let client = builder(&server)
        .max_retries(0)
        .retry_delay(Duration::ZERO)
        .build()
        .unwrap();

    assert!(matches!(
        client.get(&id("132539691")).await.unwrap_err(),
        Error::Status(status) if status.as_u16() == 429
    ));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn does_not_retry_lobid_500() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(500)).await;

    assert!(matches!(
        instant_retry_client(&server)
            .get(&id("132539691"))
            .await
            .unwrap_err(),
        Error::Status(status) if status.as_u16() == 500
    ));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn retries_resolve_after_429() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gnd/132539691.json"))
        .respond_with(ResponseTemplate::new(429))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(200)).await;

    assert!(
        instant_retry_client(&server)
            .resolve(&id("132539691"))
            .await
            .unwrap()
            .is_current()
    );
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn retries_search_after_429() {
    let server = MockServer::start().await;
    let body = format!(r#"{{"totalItems": 1, "member": [{PERSON}]}}"#);
    Mock::given(method("GET"))
        .and(path("/gnd/search"))
        .respond_with(ResponseTemplate::new(429))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    mount(
        &server,
        "/gnd/search",
        ResponseTemplate::new(200).set_body_string(body),
    )
    .await;

    let result = instant_retry_client(&server)
        .search("Manske")
        .send()
        .await
        .unwrap();
    assert_eq!(result.total, 1);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn paces_requests_to_the_same_host() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(200).set_body_string(PERSON),
    )
    .await;

    let client = builder(&server)
        .min_request_interval(Duration::from_millis(50))
        .build()
        .unwrap();
    let clone = client.clone();

    let start = Instant::now();
    client.get(&id("132539691")).await.unwrap();
    clone.get(&id("132539691")).await.unwrap();
    assert!(start.elapsed() >= Duration::from_millis(40));
}

#[tokio::test]
async fn resolve_final_reports_not_found() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/999999999.json", ResponseTemplate::new(404)).await;

    assert_eq!(
        client(&server)
            .resolve_final(&id("999999999"))
            .await
            .unwrap(),
        IdStatus::NotFound
    );
}

#[tokio::test]
async fn resolve_final_propagates_status_errors() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(500)).await;

    assert!(matches!(
        client(&server)
            .resolve_final(&id("132539691"))
            .await
            .unwrap_err(),
        Error::Status(status) if status.as_u16() == 500
    ));
}

#[tokio::test]
async fn get_rejects_invalid_utf8() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(200).set_body_bytes(vec![0xff, 0xfe]),
    )
    .await;

    assert!(matches!(
        client(&server).get(&id("132539691")).await.unwrap_err(),
        Error::Parse(_)
    ));
}

#[tokio::test]
async fn rejects_redirects_without_location() {
    let server = MockServer::start().await;
    mount(&server, "/gnd/132539691.json", ResponseTemplate::new(301)).await;

    assert!(matches!(
        client(&server).get(&id("132539691")).await.unwrap_err(),
        Error::Redirect(_)
    ));
}

#[tokio::test]
async fn resolve_rejects_invalid_redirect_ids() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(301).insert_header("Location", "/gnd/bad!id"),
    )
    .await;

    assert!(matches!(
        client(&server).resolve(&id("132539691")).await.unwrap_err(),
        Error::Parse(_)
    ));
}

#[tokio::test]
async fn rejects_unparseable_redirect_locations() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(301).insert_header("Location", "http://["),
    )
    .await;

    assert!(matches!(
        client(&server).get(&id("132539691")).await.unwrap_err(),
        Error::Redirect(_)
    ));
}

#[tokio::test]
async fn rejects_redirects_to_other_schemes() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(301).insert_header("Location", "ftp://d-nb.info/gnd/132539691"),
    )
    .await;

    assert!(matches!(
        client(&server).get(&id("132539691")).await.unwrap_err(),
        Error::Redirect(_)
    ));
}

#[test]
fn rejects_invalid_base_urls() {
    assert!(matches!(
        Client::builder()
            .base_url(Backend::Lobid, "not a url")
            .build(),
        Err(Error::Parse(_))
    ));
    #[cfg(feature = "dnb")]
    assert!(matches!(
        Client::builder()
            .base_url(Backend::Dnb, "not a url")
            .build(),
        Err(Error::Parse(_))
    ));
}

#[tokio::test]
async fn uses_supplied_http_client() {
    let server = MockServer::start().await;
    mount(
        &server,
        "/gnd/132539691.json",
        ResponseTemplate::new(200).set_body_string(PERSON),
    )
    .await;

    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let client = builder(&server).http_client(http).build().unwrap();
    let record = client.get(&id("132539691")).await.unwrap();
    assert_eq!(record.id.as_str(), "132539691");
}

#[tokio::test]
async fn retries_transient_transport_errors() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);

    let client = Client::builder()
        .base_url(Backend::Lobid, format!("http://{address}"))
        .max_retries(1)
        .retry_delay(Duration::ZERO)
        .build()
        .unwrap();
    assert!(matches!(
        client.get(&id("132539691")).await.unwrap_err(),
        Error::Http(_)
    ));
}

#[cfg(feature = "dnb")]
mod dnb {
    use super::*;
    use wiremock::matchers::header;

    const DNB_PERSON: &str = include_str!("fixtures/dnb/person_132539691.ttl");

    fn lobid_with_dnb_fallback(server: &MockServer) -> Client {
        builder(server)
            .fallback(Backend::Dnb)
            .base_url(Backend::Dnb, server.uri())
            .build()
            .unwrap()
    }

    #[tokio::test]
    async fn get_falls_back_to_dnb() {
        let server = MockServer::start().await;
        mount(&server, "/gnd/132539691.json", ResponseTemplate::new(500)).await;
        mount(
            &server,
            "/gnd/132539691/about/lds.ttl",
            ResponseTemplate::new(200).set_body_string(DNB_PERSON),
        )
        .await;

        let record = lobid_with_dnb_fallback(&server)
            .get(&id("132539691"))
            .await
            .unwrap();
        assert_eq!(record.source, Backend::Dnb);
        assert_eq!(record.id.as_str(), "132539691");
    }

    #[tokio::test]
    async fn resolve_falls_back_to_dnb() {
        let server = MockServer::start().await;
        mount(&server, "/gnd/1188347497.json", ResponseTemplate::new(500)).await;
        mount(
            &server,
            "/gnd/1188347497/about/lds.ttl",
            ResponseTemplate::new(301).insert_header("Location", "/gnd/1186749938"),
        )
        .await;

        assert_eq!(
            lobid_with_dnb_fallback(&server)
                .resolve(&id("1188347497"))
                .await
                .unwrap(),
            IdStatus::Merged {
                into: id("1186749938")
            }
        );
    }

    #[tokio::test]
    async fn retries_dnb_500() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/gnd/132539691/about/lds.ttl"))
            .respond_with(ResponseTemplate::new(500))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        mount(
            &server,
            "/gnd/132539691/about/lds.ttl",
            ResponseTemplate::new(200).set_body_string(DNB_PERSON),
        )
        .await;

        let client = Client::builder()
            .backend(Backend::Dnb)
            .base_url(Backend::Dnb, server.uri())
            .retry_delay(Duration::ZERO)
            .build()
            .unwrap();

        let record = client.get(&id("132539691")).await.unwrap();
        assert_eq!(record.source, Backend::Dnb);
        assert_eq!(server.received_requests().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn dnb_only_client_does_not_search() {
        let client = Client::builder().backend(Backend::Dnb).build().unwrap();
        assert!(matches!(
            client.search("Manske").send().await.unwrap_err(),
            Error::Unsupported(_)
        ));
    }

    #[tokio::test]
    async fn sends_configured_user_agent() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/gnd/132539691.json"))
            .and(header("user-agent", "my-tool/1.0"))
            .respond_with(ResponseTemplate::new(200).set_body_string(PERSON))
            .mount(&server)
            .await;

        let client = builder(&server).user_agent("my-tool/1.0").build().unwrap();
        client.get(&id("132539691")).await.unwrap();
    }

    #[tokio::test]
    async fn fallback_not_found_returns_original_id() {
        let server = MockServer::start().await;
        mount(&server, "/gnd/999999999.json", ResponseTemplate::new(404)).await;
        mount(
            &server,
            "/gnd/999999999/about/lds.ttl",
            ResponseTemplate::new(404),
        )
        .await;

        assert!(matches!(
            lobid_with_dnb_fallback(&server)
                .get(&id("999999999"))
                .await
                .unwrap_err(),
            Error::NotFound(missing) if missing.as_str() == "999999999"
        ));
    }

    #[tokio::test]
    async fn fallback_errors_are_returned() {
        let server = MockServer::start().await;
        mount(&server, "/gnd/999999999.json", ResponseTemplate::new(404)).await;
        mount(
            &server,
            "/gnd/999999999/about/lds.ttl",
            ResponseTemplate::new(500),
        )
        .await;

        let client = builder(&server)
            .fallback(Backend::Dnb)
            .base_url(Backend::Dnb, server.uri())
            .max_retries(0)
            .build()
            .unwrap();
        assert!(matches!(
            client.get(&id("999999999")).await.unwrap_err(),
            Error::Status(status) if status.as_u16() == 500
        ));
    }
}
