use axum::http::{header, HeaderMap};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, RngCore};
use scrypt::{scrypt, Params};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

pub fn sha256_hex(input: &str) -> String {
    hex::encode(Sha256::digest(input.as_bytes()))
}

pub fn ct_eq_str(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

pub fn random_hex(bytes: usize) -> String {
    let mut random = vec![0_u8; bytes];
    OsRng.fill_bytes(&mut random);
    hex::encode(random)
}

pub fn scrypt_hash_node_compat(password: &str) -> anyhow::Result<String> {
    let salt = random_hex(16);
    let params = Params::new(14, 8, 1, 64)?;
    let mut hash = [0_u8; 64];
    scrypt(password.as_bytes(), salt.as_bytes(), &params, &mut hash)?;
    Ok(format!("{salt}:{}", hex::encode(hash)))
}

pub fn scrypt_verify_node_compat(password: &str, stored: &str) -> bool {
    let Some((salt, expected_hex)) = stored.split_once(':') else {
        return false;
    };
    let Ok(expected) = hex::decode(expected_hex) else {
        return false;
    };
    if expected.len() != 64 {
        return false;
    }
    let Ok(params) = Params::new(14, 8, 1, 64) else {
        return false;
    };
    let mut actual = [0_u8; 64];
    if scrypt(password.as_bytes(), salt.as_bytes(), &params, &mut actual).is_err() {
        return false;
    }
    actual.ct_eq(expected.as_slice()).into()
}

pub fn hmac_sha256_base64url(secret: &str, payload: &str) -> String {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes())
        .expect("HMAC accepts keys of any length");
    mac.update(payload.as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

pub fn verify_hmac_sha256_base64url(secret: &str, payload: &str, sig: &str) -> bool {
    let Ok(signature) = URL_SAFE_NO_PAD.decode(sig) else {
        return false;
    };
    let Ok(mut mac) = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(payload.as_bytes());
    mac.verify_slice(&signature).is_ok()
}

pub fn get_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    for value in headers.get_all(header::COOKIE) {
        let Ok(value) = value.to_str() else {
            continue;
        };
        for pair in value.split(';') {
            if let Some((cookie_name, cookie_value)) = pair.trim().split_once('=') {
                if cookie_name == name {
                    return Some(cookie_value.to_owned());
                }
            }
        }
    }
    None
}

pub fn build_cookie(name: &str, value: &str, max_age_secs: i64, secure: bool) -> String {
    let mut cookie = format!(
        "{name}={value}; Max-Age={max_age_secs}; HttpOnly; Path=/; SameSite=Lax"
    );
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

#[cfg(test)]
mod tests {
    use axum::http::{header, HeaderMap, HeaderValue};

    use super::{
        build_cookie, ct_eq_str, get_cookie, hmac_sha256_base64url, scrypt_hash_node_compat,
        scrypt_verify_node_compat, sha256_hex, verify_hmac_sha256_base64url,
    };

    #[test]
    fn verifies_node_generated_scrypt_vector() {
        let stored = "000102030405060708090a0b0c0d0e0f:2d05cd998694307d09324d39091e7dc45d610b22758eed53785ff7350464575493564fea574b76976b7c97ba84a602b4c3cabfc988f8a9dec764aaf978f40d72";
        assert!(scrypt_verify_node_compat(
            "correct horse battery staple",
            stored
        ));
        assert!(!scrypt_verify_node_compat("wrong password", stored));

        let generated = scrypt_hash_node_compat("another password").unwrap();
        assert!(scrypt_verify_node_compat("another password", &generated));
        assert!(!scrypt_verify_node_compat("incorrect", &generated));
    }

    #[test]
    fn verifies_wesplit_hmac_vector() {
        let payload = "jimmy.1893456000";
        let signature = "BtMe3Ev1UB9WfaJrTHvyco1nhkNMAp0F3rLBJG4WhFI";
        assert_eq!(
            hmac_sha256_base64url("session-secret", payload),
            signature
        );
        assert!(verify_hmac_sha256_base64url(
            "session-secret",
            payload,
            signature
        ));
        assert!(!verify_hmac_sha256_base64url(
            "session-secret",
            "jimmy.1893456001",
            signature
        ));
        assert!(!verify_hmac_sha256_base64url(
            "session-secret",
            payload,
            "not+base64url"
        ));
    }

    #[test]
    fn hashes_and_compares_strings() {
        assert_eq!(
            sha256_hex("password"),
            "5e884898da28047151d0e56f8dc6292773603d0d6aabbdd62a11ef721d1542d8"
        );
        assert!(ct_eq_str("same", "same"));
        assert!(!ct_eq_str("same", "different"));
    }

    #[test]
    fn reads_and_builds_cookies() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("other=value; session=abc123"),
        );
        assert_eq!(get_cookie(&headers, "session").as_deref(), Some("abc123"));
        assert_eq!(get_cookie(&headers, "missing"), None);
        assert_eq!(
            build_cookie("session", "abc123", 3600, true),
            "session=abc123; Max-Age=3600; HttpOnly; Path=/; SameSite=Lax; Secure"
        );
    }
}
