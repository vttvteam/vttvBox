//! Pruebas de contrato del adaptador de addons contra un addon falso en 127.0.0.1.
//! El cliente es bloqueante, así que se usa dentro de `spawn_blocking`.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use application::{
    AddonError, AddonSource, DownloadError, FoundSubtitle, LinkDownloader, Progress, SourceProbe,
    StreamError, StreamProvider, StreamTarget, SubtitleFinder,
};
use domain::Addon;
use infra_addons::{FallbackSubtitles, StremioAddons};
use serde_json::json;
use std::time::{Duration, Instant};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MANIFEST: &str = "/secreto-del-usuario/manifest.json";

fn manifest(name: &str) -> serde_json::Value {
    json!({
        "id": "org.vttvbox.prueba",
        "version": "1.0.0",
        "name": name,
        "description": "Addon falso para pruebas",
        "resources": ["stream", {"name": "catalog", "types": ["series"]}],
        "types": ["movie", "series"],
        "catalogs": []
    })
}

async fn fetch(url: String) -> Result<Addon, AddonError> {
    tokio::task::spawn_blocking(move || StremioAddons.fetch(&url))
        .await
        .unwrap()
}

async fn serve(response: ResponseTemplate, calls: u64) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(MANIFEST))
        .respond_with(response)
        .expect(calls)
        .mount(&server)
        .await;
    server
}

#[tokio::test(flavor = "multi_thread")]
async fn valid_manifest_gives_the_addon_name_version_and_capabilities() {
    let server = serve(
        ResponseTemplate::new(200).set_body_json(manifest(" Addon de prueba ")),
        1,
    )
    .await;
    let url = format!("{}{MANIFEST}", server.uri());
    let addon = fetch(url.clone()).await.unwrap();
    assert_eq!(
        addon,
        Addon {
            manifest_url: url,
            name: "Addon de prueba".into(),
            version: Some("1.0.0".into()),
            resources: vec!["stream".into(), "catalog".into()],
            types: vec!["movie".into(), "series".into()],
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn manifest_without_version_or_resources_is_rejected() {
    for field in ["version", "resources"] {
        let mut body = manifest("Prueba");
        body.as_object_mut().unwrap().remove(field);
        let server = serve(ResponseTemplate::new(200).set_body_json(body), 1).await;
        let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
        assert!(
            matches!(result, Err(AddonError::NotAnAddon(_))),
            "{field}: {result:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_web_page_is_not_an_addon() {
    let page = ResponseTemplate::new(200).set_body_string("<html><body>hola</body></html>");
    let server = serve(page, 1).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn json_that_is_not_a_manifest_is_not_an_addon() {
    let server = serve(
        ResponseTemplate::new(200).set_body_json(json!({"hola": 1})),
        1,
    )
    .await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn manifest_without_name_is_rejected() {
    let server = serve(ResponseTemplate::new(200).set_body_json(manifest("  ")), 1).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn not_found_is_not_retried() {
    let server = serve(ResponseTemplate::new(404), 1).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn server_errors_are_retried_three_times() {
    let server = serve(ResponseTemplate::new(503), 3).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::Unavailable(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transient_error_then_success_adds_the_addon() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(MANIFEST))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(MANIFEST))
        .respond_with(ResponseTemplate::new(200).set_body_json(manifest("Tras reintento")))
        .mount(&server)
        .await;
    let addon = fetch(format!("{}{MANIFEST}", server.uri())).await.unwrap();
    assert_eq!(addon.name, "Tras reintento");
}

#[tokio::test(flavor = "multi_thread")]
async fn oversized_response_is_rejected() {
    let body = "x".repeat(1024 * 1024 + 1);
    let server = serve(ResponseTemplate::new(200).set_body_string(body), 1).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

/// RNF-04.1: con un addon que no responde, la espera total no pasa de 10 s (+1 s).
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_addon_is_abandoned_after_ten_seconds() {
    let slow = ResponseTemplate::new(200)
        .set_body_json(manifest("Lento"))
        .set_delay(Duration::from_secs(30));
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(MANIFEST))
        .respond_with(slow)
        .mount(&server)
        .await;
    let start = Instant::now();
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    let elapsed = start.elapsed();
    assert!(
        matches!(result, Err(AddonError::Unavailable(_))),
        "{result:?}"
    );
    // El fallo ya prueba que no esperó la respuesta de los 30 s; el tope exacto de 10 s se prueba
    // sin reloj real en `lib.rs`. Una máquina cargada solo puede alargar la espera.
    assert!(elapsed >= Duration::from_secs(9), "{elapsed:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn network_errors_do_not_reveal_the_address() {
    // Puerto cerrado. No sirve soltar un `MockServer`: vuelve a la reserva sin cerrarse y la
    // petición acaba en el servidor de otra prueba.
    let uri = "http://127.0.0.1:9";
    let result = fetch(format!("{uri}{MANIFEST}")).await;
    let message = result.unwrap_err().to_string();
    assert!(!message.contains("secreto-del-usuario"), "{message}");
}

const STREAMS: &str = "/secreto-del-usuario/stream/movie/tt0111161.json";

fn movie() -> StreamTarget {
    StreamTarget::Movie {
        imdb_id: "tt0111161".into(),
    }
}

async fn streams(
    server: &MockServer,
    wait: Duration,
) -> (Result<Vec<domain::Stream>, StreamError>, Duration) {
    let addon = Addon {
        manifest_url: format!("{}{MANIFEST}", server.uri()),
        name: "Prueba".into(),
        version: None,
        resources: Vec::new(),
        types: Vec::new(),
    };
    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let result = StremioAddons.streams(&addon, &movie(), wait);
        (result, started.elapsed())
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn streams_are_requested_under_the_addon_path_and_parsed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(STREAMS))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"streams": [
            {"url": "http://127.0.0.1:1/video.m3u8", "name": "HLS"},
            {"infoHash": "abc"}
        ]})))
        .expect(1)
        .mount(&server)
        .await;
    let (result, _) = streams(&server, Duration::from_secs(5)).await;
    let result = result.unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(
        result[0].source,
        domain::StreamSource::Url("http://127.0.0.1:1/video.m3u8".into())
    );
    assert_eq!(result[0].addon, "Prueba");
}

#[tokio::test(flavor = "multi_thread")]
async fn episode_streams_are_requested_with_the_series_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/secreto-del-usuario/stream/series/tt0903747:2:5.json",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"streams": [
            {"url": "http://127.0.0.1:1/e.mkv", "name": "MKV"}
        ]})))
        .expect(1)
        .mount(&server)
        .await;
    let addon = Addon {
        manifest_url: format!("{}{MANIFEST}", server.uri()),
        name: "Prueba".into(),
        version: None,
        resources: Vec::new(),
        types: Vec::new(),
    };
    let episode = StreamTarget::Episode {
        imdb_id: "tt0903747".into(),
        season: 2,
        episode: 5,
    };
    let result = tokio::task::spawn_blocking(move || {
        StremioAddons.streams(&addon, &episode, Duration::from_secs(5))
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(
        result[0].source,
        domain::StreamSource::Url("http://127.0.0.1:1/e.mkv".into())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slow_addon_is_abandoned_at_the_wait_it_was_given() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(STREAMS))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"streams": []}))
                // Menos que el presupuesto de 10 s: si se ignorara la espera dada, llegaría.
                .set_delay(Duration::from_secs(5)),
        )
        .mount(&server)
        .await;
    let (result, elapsed) = streams(&server, Duration::from_secs(1)).await;
    assert_eq!(result, Err(StreamError::TimedOut));
    assert!(elapsed >= Duration::from_secs(1), "{elapsed:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_addon_that_answers_inside_the_wait_is_not_cut_short() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(STREAMS))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"streams": [{"url": "http://127.0.0.1:1/a.mp4"}]}))
                .set_delay(Duration::from_secs(2)),
        )
        .mount(&server)
        .await;
    let (result, _) = streams(&server, Duration::from_secs(5)).await;
    assert_eq!(result.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_addon_without_the_stream_resource_is_unavailable_without_retrying() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(STREAMS))
        .respond_with(ResponseTemplate::new(404))
        .expect(1)
        .mount(&server)
        .await;
    let (result, _) = streams(&server, Duration::from_secs(5)).await;
    assert!(
        matches!(result, Err(StreamError::Unavailable(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_web_page_instead_of_streams_is_invalid_and_errors_do_not_leak_the_address() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(STREAMS))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html></html>"))
        .mount(&server)
        .await;
    let (result, _) = streams(&server, Duration::from_secs(5)).await;
    let error = result.unwrap_err();
    assert!(
        matches!(error, StreamError::InvalidResponse(_)),
        "{error:?}"
    );

    let dead = Addon {
        manifest_url: format!("http://127.0.0.1:9{MANIFEST}"),
        name: "Muerto".into(),
        version: None,
        resources: Vec::new(),
        types: Vec::new(),
    };
    let error = tokio::task::spawn_blocking(move || {
        StremioAddons.streams(&dead, &movie(), Duration::from_secs(2))
    })
    .await
    .unwrap()
    .unwrap_err();
    assert!(
        !format!("{error:?}").contains("secreto-del-usuario"),
        "{error:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_oversized_streams_response_is_refused() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(STREAMS))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![b' '; 1024 * 1024 + 1]))
        .mount(&server)
        .await;
    let (result, _) = streams(&server, Duration::from_secs(5)).await;
    assert!(
        matches!(result, Err(StreamError::Unavailable(_))),
        "{result:?}"
    );
}

async fn subtitle(server: &MockServer, wait: Duration) -> (Result<String, StreamError>, Duration) {
    let subtitle = domain::Subtitle {
        url: format!("{}/subs/es.srt", server.uri()),
        lang: "spa".into(),
    };
    let started = Instant::now();
    let result = tokio::task::spawn_blocking(move || StremioAddons.subtitle(&subtitle, wait))
        .await
        .unwrap();
    (result, started.elapsed())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subtitle_is_downloaded_as_text() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/subs/es.srt"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(&b"1\n00:00:01,000 --> 00:00:02,000\nA\xF1o\n"[..]),
        )
        .expect(1)
        .mount(&server)
        .await;
    let (result, _) = subtitle(&server, Duration::from_secs(5)).await;
    assert!(result.unwrap().contains("Año"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_oversized_subtitle_is_refused_and_a_server_error_is_retried() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/subs/es.srt"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![b'a'; 1024 * 1024 + 1]))
        .expect(1)
        .mount(&server)
        .await;
    let (result, _) = subtitle(&server, Duration::from_secs(5)).await;
    assert!(
        matches!(result, Err(StreamError::Unavailable(_))),
        "{result:?}"
    );

    let flaky = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/subs/es.srt"))
        .respond_with(ResponseTemplate::new(503))
        .expect(3)
        .mount(&flaky)
        .await;
    let (result, _) = subtitle(&flaky, Duration::from_secs(5)).await;
    assert!(
        matches!(result, Err(StreamError::Unavailable(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slow_subtitle_server_is_abandoned_at_the_wait_it_was_given() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/subs/es.srt"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_secs(5))
                .set_body_string("x"),
        )
        .mount(&server)
        .await;
    let (result, _) = subtitle(&server, Duration::from_secs(1)).await;
    // La respuesta tarda 5 s: agotar el tiempo prueba que se respetó la espera dada.
    assert_eq!(result, Err(StreamError::TimedOut));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subtitle_address_that_is_not_http_is_not_requested() {
    let subtitle = domain::Subtitle {
        url: "file:///C:/secreto.srt".into(),
        lang: String::new(),
    };
    let result = tokio::task::spawn_blocking(move || {
        StremioAddons.subtitle(&subtitle, Duration::from_secs(1))
    })
    .await
    .unwrap();
    assert!(matches!(result, Err(StreamError::InvalidResponse(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn fallback_subtitles_are_requested_for_the_episode_and_validated() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/subtitles/series/tt1:2:3.json"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"subtitles": [
                {"id": "1", "url": "https://127.0.0.1:1/1", "lang": "spa", "subtitleFileName": "a.srt"},
                {"id": "2", "url": "file:///C:/secreto.srt", "lang": "spa"},
                {"id": "3", "lang": "eng"},
                "no es un objeto"
            ]})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let finder = FallbackSubtitles::at(&format!("{}/manifest.json", server.uri()));
    let target = StreamTarget::Episode {
        imdb_id: "tt1".into(),
        season: 2,
        episode: 3,
    };
    let (found, missing) = tokio::task::spawn_blocking(move || {
        let wait = Duration::from_secs(5);
        let movie = StreamTarget::Movie {
            imdb_id: "tt2".into(),
        };
        (finder.find(&target, wait), finder.find(&movie, wait))
    })
    .await
    .unwrap();
    assert_eq!(
        found.unwrap(),
        [FoundSubtitle {
            file_name: "a.srt".into(),
            subtitle: domain::Subtitle {
                url: "https://127.0.0.1:1/1".into(),
                lang: "spa".into(),
            },
        }]
    );
    assert!(matches!(missing, Err(StreamError::Unavailable(_))));
}

/// HU-36: a un addon instalado se le pregunta en su propia dirección, con lo que lleve.
#[tokio::test(flavor = "multi_thread")]
async fn an_installed_addon_is_asked_for_subtitles_at_its_own_address() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/secreto-del-usuario/subtitles/movie/tt1.json"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"subtitles": [
                {"id": "1", "url": "https://127.0.0.1:1/1", "lang": "spa", "title": "Peli.2010.WEB"}
            ]})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let addon = Addon {
        manifest_url: format!("{}{MANIFEST}", server.uri()),
        name: "Subtítulos".into(),
        version: None,
        resources: vec!["subtitles".into()],
        types: vec![],
    };
    let found = tokio::task::spawn_blocking(move || {
        let movie = StreamTarget::Movie {
            imdb_id: "tt1".into(),
        };
        StremioAddons.subtitles(&addon, &movie, Duration::from_secs(5))
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!(found[0].file_name, "Peli.2010.WEB");
    assert_eq!(found[0].subtitle.lang, "spa");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "usa la red: consulta el servicio real de respaldo"]
async fn the_real_fallback_service_answers_and_its_files_are_readable() {
    let text = tokio::task::spawn_blocking(|| {
        let wait = Duration::from_secs(20);
        let movie = StreamTarget::Movie {
            imdb_id: "tt0111161".into(),
        };
        let found = FallbackSubtitles::default().find(&movie, wait).unwrap();
        let spanish = found.iter().find(|f| f.subtitle.lang == "spa").unwrap();
        assert!(!spanish.file_name.is_empty());
        StremioAddons.subtitle(&spanish.subtitle, wait).unwrap()
    })
    .await
    .unwrap();
    assert!(text.contains("-->"));
}

/// HU-122: basta el principio, y se pide solo eso.
#[tokio::test(flavor = "multi_thread")]
async fn a_direct_source_answers_with_the_start_of_its_video() {
    let server = MockServer::start().await;
    let video =
        |status, kind: &str, body: Vec<u8>| ResponseTemplate::new(status).set_body_raw(body, kind);
    for (at, response) in [
        // Más que el límite de las respuestas de addons: aquí no se lee entero.
        ("/entero", video(200, "video/mp4", vec![7; 3 << 20])),
        ("/vacio", video(200, "video/mp4", vec![])),
        (
            "/pagina",
            video(200, "text/html; charset=utf-8", b"<p>".to_vec()),
        ),
        ("/no-esta", video(404, "video/mp4", vec![7])),
        (
            "/parte",
            video(206, "video/mp4", vec![7; 65536])
                .insert_header("content-range", "bytes 0-65535/5000000000"),
        ),
        (
            "/sin-total",
            video(206, "video/mp4", vec![7]).insert_header("content-range", "bytes 0-0/*"),
        ),
        ("/lista", video(200, "text/plain", b"#EXTM3U\n".to_vec())),
        (
            "/lista-corta",
            video(200, "application/vnd.apple.mpegURL", b"#EXT".to_vec()),
        ),
        (
            "/lento",
            video(200, "video/mp4", vec![7]).set_delay(Duration::from_secs(5)),
        ),
    ] {
        Mock::given(method("GET"))
            .and(path(at))
            .and(header("range", "bytes=0-65535"))
            .respond_with(response)
            .mount(&server)
            .await;
    }
    let answers = async |url: String| {
        let wait = Duration::from_secs(1);
        tokio::task::spawn_blocking(move || StremioAddons.answers(&url, wait))
            .await
            .unwrap()
    };
    // AD-195: el tamaño entero, no el del trozo pedido, y si es HLS.
    for (at, size, hls) in [
        ("/entero", Some(3 << 20), false),
        ("/parte", Some(5_000_000_000), false),
        ("/sin-total", None, false),
        ("/lista", None, true),
        ("/lista-corta", None, true),
    ] {
        let found = answers(format!("{}{at}", server.uri())).await;
        assert_eq!(found, Ok(SourceProbe { size, hls }), "{at}");
    }
    // CA-152.3: con cualquier tipo declarado, ni texto ni un comprimido son un video.
    for (at, body) in [
        ("/json", br#"{"error":"sin permiso"}"#.to_vec()),
        ("/texto", b"Link expired".to_vec()),
        ("/comprimido", b"Rar!\x1a\x07\x00".to_vec()),
        ("/ejecutable", b"MZ\x90\x00\x03".to_vec()),
    ] {
        Mock::given(method("GET"))
            .and(path(at))
            .respond_with(video(200, "video/mp4", body))
            .mount(&server)
            .await;
    }
    for at in [
        "/vacio",
        "/pagina",
        "/no-esta",
        "/json",
        "/texto",
        "/comprimido",
        "/ejecutable",
    ] {
        let result = answers(format!("{}{at}", server.uri())).await;
        assert!(matches!(result, Err(StreamError::Unavailable(_))), "{at}");
    }
    let slow = answers(format!("{}/lento", server.uri())).await;
    assert_eq!(slow, Err(StreamError::TimedOut));
    let file = answers("file:///C:/video.mp4".into()).await;
    assert!(matches!(file, Err(StreamError::InvalidResponse(_))));
}

/// Baja `url` a `to`, con lo que ya tenga, y dice cómo acabó y cuánto recibió.
async fn save(url: String, to: std::path::PathBuf) -> (Result<(), DownloadError>, u64) {
    tokio::task::spawn_blocking(move || {
        let progress = Progress::new(0, None, |_, _| {});
        let result = StremioAddons.download(&url, &to, &progress);
        (result, progress.received())
    })
    .await
    .unwrap()
}

/// CA-141.8: sigue desde lo recibido si el servidor deja; si no, empieza de cero.
#[tokio::test(flavor = "multi_thread")]
async fn a_direct_download_continues_or_starts_again() {
    let server = MockServer::start().await;
    let part = ResponseTemplate::new(206)
        .insert_header("Content-Range", "bytes 4-9/10")
        .set_body_bytes(b"456789");
    let other = ResponseTemplate::new(206)
        .insert_header("Content-Range", "bytes 0-9/10")
        .set_body_bytes(b"0123456789");
    let whole = ResponseTemplate::new(200).set_body_bytes(b"0123456789");
    let done = ResponseTemplate::new(416).insert_header("Content-Range", "bytes */4");
    for (at, response) in [
        ("/sigue", part),
        ("/otro", other),
        ("/entero", whole),
        ("/completo", done),
        ("/caducado", ResponseTemplate::new(403)),
    ] {
        Mock::given(method("GET"))
            .and(path(at))
            .and(header("Range", "bytes=4-"))
            .respond_with(response)
            .expect(1)
            .mount(&server)
            .await;
    }
    let to = std::env::temp_dir().join(format!("vttvbox-enlace-{}.part", std::process::id()));
    let cases = [
        ("/sigue", true, "0123456789"),
        ("/entero", true, "0123456789"),
        ("/completo", true, "0123"),
        // Lo recibido no se toca si lo nuevo no se puede unir.
        ("/otro", false, "0123"),
        ("/caducado", false, "0123"),
    ];
    for (at, ok, left) in cases {
        std::fs::write(&to, "0123").unwrap();
        let (result, received) = save(format!("{}{at}", server.uri()), to.clone()).await;
        assert_eq!(result.is_ok(), ok, "{at}: {result:?}");
        assert_eq!(std::fs::read_to_string(&to).unwrap(), left, "{at}");
        assert_eq!(received, left.len() as u64, "{at}");
    }
    std::fs::remove_file(&to).unwrap();
}

/// CA-165.1 y CA-165.4: las pistas de un enlace directo se leen por partes, sin bajar el vídeo.
#[tokio::test]
async fn the_tracks_of_a_direct_link_are_read_by_ranges() {
    let padding = vec![0; 8 << 20];
    let server = MockServer::start().await;
    // Un fallo pasajero se reintenta.
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    for (at, file) in [
        ("/mkv", infra_media::fixtures::mkv(&padding)),
        ("/mp4", infra_media::fixtures::mp4(&padding)),
    ] {
        Mock::given(method("GET"))
            .and(path(at))
            .respond_with(move |request: &wiremock::Request| {
                let range = request.headers["range"].to_str().unwrap();
                let (from, to) = range["bytes=".len()..].split_once('-').unwrap();
                let from: usize = from.parse().unwrap();
                let to = to.parse::<usize>().unwrap().min(file.len() - 1);
                ResponseTemplate::new(206)
                    .insert_header("content-range", format!("bytes {from}-{to}/{}", file.len()))
                    .set_body_bytes(&file[from..=to])
            })
            .mount(&server)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/entero"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(infra_media::fixtures::mkv(b"x")))
        .mount(&server)
        .await;
    let tracks = async |at: &str, cancelled: bool| {
        let url = format!("{}{at}", server.uri());
        tokio::task::spawn_blocking(move || {
            StremioAddons.tracks(&url, Duration::from_secs(5), &cancelled.into())
        })
        .await
        .unwrap()
    };
    for at in ["/mkv", "/mp4"] {
        let found = tracks(at, false).await.unwrap();
        assert_eq!(found.audio.len(), 2, "{at}");
        assert_eq!(found.audio[0].title.as_deref(), Some("Latino"), "{at}");
    }
    let asked = server.received_requests().await.unwrap().len();
    assert!(asked <= 7, "{asked} peticiones");
    assert!(tracks("/entero", false).await.is_err());
    assert!(tracks("/mkv", true).await.is_err());
}

/// CA-183.1 y CA-183.3: un enlace recibe una sola petición por su principio, se lean o no sus
/// pistas, y leerlas sigue con la misma respuesta.
#[tokio::test]
async fn a_direct_link_is_asked_for_its_start_once() {
    let file = infra_media::fixtures::mkv(&vec![0; 8 << 20]);
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(move |request: &wiremock::Request| {
            let range = request.headers["range"].to_str().unwrap();
            let (from, to) = range["bytes=".len()..].split_once('-').unwrap();
            let from: usize = from.parse().unwrap();
            let to = to.parse::<usize>().unwrap().min(file.len() - 1);
            ResponseTemplate::new(206)
                .insert_header("content-range", format!("bytes {from}-{to}/{}", file.len()))
                .set_body_bytes(&file[from..=to])
        })
        .mount(&server)
        .await;
    let url = format!("{}/mkv", server.uri());
    let starts = async || {
        let asked = server.received_requests().await.unwrap();
        let start = |r: &&wiremock::Request| r.headers["range"] == "bytes=0-65535";
        (asked.iter().filter(start).count(), asked.len())
    };
    for (read, links) in [(false, 1), (true, 2)] {
        let url = url.clone();
        tokio::task::spawn_blocking(move || {
            let wait = Duration::from_secs(5);
            let (probe, tracks) = StremioAddons.open(&url, wait, wait).unwrap();
            assert!(!probe.hls);
            if read {
                assert_eq!(tracks(&false.into()).unwrap().audio.len(), 2);
            }
        })
        .await
        .unwrap();
        let (start, all) = starts().await;
        assert_eq!(start, links);
        if !read {
            assert_eq!(all, 1);
        }
    }
}

/// CA-183.3: con la respuesta reutilizada, las pistas conservan su plazo de 10 s aunque la primera
/// petición tenga 30. `wiremock` no puede parar un cuerpo a medias: aquí hace de servidor un socket.
#[test]
fn a_stalled_first_block_is_cut_at_the_tracks_wait() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/mkv", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let _ = socket.read(&mut [0; 4096]).unwrap();
        socket
            .write_all(
                b"HTTP/1.1 206 Partial Content\r\nContent-Type: video/mp4\r\n\
                  Content-Range: bytes 0-65535/1000000\r\nContent-Length: 65536\r\n\r\n",
            )
            .unwrap();
        socket.write_all(&[0; 64]).unwrap();
        // El resto no llega; la conexión sigue abierta hasta que el cliente la suelta.
        let _ = socket.read(&mut [0; 1]);
    });
    let (first, tracks_wait) = (Duration::from_secs(30), Duration::from_secs(10));
    let (_, tracks) = StremioAddons.open(&url, first, tracks_wait).unwrap();
    let start = std::time::Instant::now();
    assert_eq!(tracks(&false.into()), Err(StreamError::TimedOut));
    let after = start.elapsed();
    assert!((9..15).contains(&after.as_secs()), "{after:?}");
    drop(server);
}
