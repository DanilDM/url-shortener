use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};

pub fn hash(password: String) -> Result<String, String> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|_| "Password hashing failed".to_string())
}

pub fn verify(password: &str, hash: &str) -> bool {
    let Ok(parsed_hash) = PasswordHash::new(hash) else {
        return false;
    };

    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "someVERYsmart--__PASSWORD";

    #[test]
    fn hash_returns_argon2id_phc_string() {
        let hashed = hash(PASSWORD.to_string()).expect("hashing should succeed");

        assert!(hashed.starts_with("$argon2id$"));

        let parts: Vec<&str> = hashed.split('$').collect();
        assert_eq!(parts.len(), 6, "unexpected PHC format: {hashed}");
        assert_eq!(parts[0], "");
        assert_eq!(parts[1], "argon2id");
        assert_eq!(parts[2], "v=19");
    }

    #[test]
    fn hash_output_is_parseable() {
        let hashed = hash(PASSWORD.to_string()).unwrap();
        assert!(PasswordHash::new(&hashed).is_ok());
    }

    #[test]
    fn hash_does_not_contain_plaintext() {
        let hashed = hash(PASSWORD.to_string()).unwrap();
        assert!(!hashed.contains(PASSWORD));
    }

    #[test]
    fn hashing_same_password_twice_gives_different_hashes() {
        let h1 = hash(PASSWORD.to_string()).unwrap();
        let h2 = hash(PASSWORD.to_string()).unwrap();

        assert_ne!(h1, h2, "salts should be random per call");
        assert!(verify(PASSWORD, &h1));
        assert!(verify(PASSWORD, &h2));
    }

    #[test]
    fn verify_accepts_correct_password() {
        let hashed = hash(PASSWORD.to_string()).unwrap();
        assert!(verify(PASSWORD, &hashed));
    }

    #[test]
    fn verify_rejects_wrong_password() {
        let hashed = hash(PASSWORD.to_string()).unwrap();
        assert!(!verify("wrong password", &hashed));
    }

    #[test]
    fn verify_is_case_sensitive() {
        let hashed = hash("Password123".to_string()).unwrap();
        assert!(verify("Password123", &hashed));
        assert!(!verify("password123", &hashed));
    }

    #[test]
    fn verify_rejects_password_with_extra_or_missing_characters() {
        let hashed = hash(PASSWORD.to_string()).unwrap();
        assert!(!verify(&format!("{PASSWORD} "), &hashed));
        assert!(!verify(&PASSWORD[..PASSWORD.len() - 1], &hashed));
        assert!(!verify(&format!(" {PASSWORD}"), &hashed));
    }

    #[test]
    fn empty_password_round_trips() {
        let hashed = hash(String::new()).expect("empty password should hash");
        assert!(verify("", &hashed));
        assert!(!verify("not empty", &hashed));
    }

    #[test]
    fn non_empty_password_does_not_match_empty_hash_input() {
        let hashed = hash(PASSWORD.to_string()).unwrap();
        assert!(!verify("", &hashed));
    }

    #[test]
    fn password_with_null_bytes_round_trips() {
        let pw = "before\0after";
        let hashed = hash(pw.to_string()).unwrap();

        assert!(verify(pw, &hashed));
        assert!(!verify("before", &hashed));
    }

    #[test]
    fn long_password_round_trips() {
        let pw = "a".repeat(10_000);
        let hashed = hash(pw.clone()).unwrap();

        assert!(verify(&pw, &hashed));
        assert!(!verify(&"a".repeat(9_999), &hashed));
    }

    #[test]
    fn verify_rejects_hash_of_different_password() {
        let other = hash("some other password".to_string()).unwrap();
        assert!(!verify(PASSWORD, &other));
    }

    #[test]
    fn verify_returns_false_for_empty_hash() {
        assert!(!verify(PASSWORD, ""));
    }

    #[test]
    fn verify_returns_false_for_garbage_hash() {
        assert!(!verify(PASSWORD, "not a valid hash"));
        assert!(!verify(PASSWORD, "$argon2id$"));
        assert!(!verify(PASSWORD, "$argon2id$v=19$m=19456,t=2,p=1$"));
        assert!(!verify(PASSWORD, "$$$$$"));
    }

    #[test]
    fn verify_returns_false_for_plaintext_passed_as_hash() {
        assert!(!verify(PASSWORD, PASSWORD));
    }

    #[test]
    fn verify_returns_false_for_unsupported_algorithm() {
        let fake = "$bcrypt$v=1$m=19456,t=2,p=1$c29tZXNhbHQ$aGFzaGhhc2hoYXNo";
        assert!(!verify(PASSWORD, fake));
    }

    #[test]
    fn verify_returns_false_for_truncated_hash() {
        let hashed = hash(PASSWORD.to_string()).unwrap();
        let truncated = &hashed[..hashed.len() / 2];
        assert!(!verify(PASSWORD, truncated));
    }

    #[test]
    fn verify_returns_false_for_tampered_hash() {
        let hashed = hash(PASSWORD.to_string()).unwrap();

        let idx = hashed.rfind('$').unwrap() + 1;
        let original = hashed.as_bytes()[idx] as char;
        let replacement = if original == 'A' { 'B' } else { 'A' };

        let mut tampered = hashed.clone();
        tampered.replace_range(idx..idx + 1, &replacement.to_string());

        assert_ne!(hashed, tampered);
        assert!(!verify(PASSWORD, &tampered));
    }

    #[test]
    fn verify_returns_false_for_tampered_salt() {
        let hashed = hash(PASSWORD.to_string()).unwrap();

        let mut parts: Vec<String> = hashed.split('$').map(String::from).collect();
        let salt_idx = parts.len() - 2;
        let first = parts[salt_idx].chars().next().unwrap();
        let replacement = if first == 'A' { 'B' } else { 'A' };
        parts[salt_idx].replace_range(0..1, &replacement.to_string());

        let tampered = parts.join("$");
        assert!(!verify(PASSWORD, &tampered));
    }
}