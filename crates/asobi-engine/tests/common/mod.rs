use asobi_engine::{Host, HttpRequest, HttpResponse};

/// Answers every request from asobi-testsites. Nothing reaches the network.
pub struct TestSites;

impl Host for TestSites {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        Ok(match asobi_testsites::answer(&r.url, r.body.as_deref().unwrap_or_default()) {
            Some((body, kind)) => HttpResponse {
                status: 200,
                headers: vec![("content-type".into(), kind.into())],
                body: body.to_vec(),
                final_url: r.url.clone(),
            },
            None => HttpResponse { status: 404, final_url: r.url.clone(), ..Default::default() },
        })
    }
}

pub fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/../../fixtures/tachiyomi-{name}.apk", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}. Run tools/fetch-fixtures.sh first"))
}
