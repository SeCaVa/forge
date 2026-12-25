//! Pictures on their way to the interface: it takes them as the address of an image that carries it inside.

use base64::Engine as _;
use serde::Serializer;

pub fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

/// For the `png` of what the core answers, so that the answer is given as it is and nobody has to copy it field by
/// field on the way: `#[serde(rename = "imagen", serialize_with = "…")]`.
pub(crate) fn as_url<S: Serializer>(png: &[u8], s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(&data_url(png))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_picture_goes_inside_its_address() {
        assert_eq!(super::data_url(b"Hola, Forja!"), "data:image/png;base64,SG9sYSwgRm9yamEh");
        #[derive(serde::Serialize)]
        struct Shown {
            #[serde(rename = "imagen", serialize_with = "super::as_url")]
            png: Vec<u8>,
        }
        let told = serde_json::to_value(Shown { png: b"Hola, Forja!".to_vec() }).unwrap();
        assert_eq!(told, serde_json::json!({ "imagen": "data:image/png;base64,SG9sYSwgRm9yamEh" }));
    }
}
