//! Checks the bytes of password-protected PDFs, not only the in-memory settings.

use lopdf::Document;
use office_sdk::OfficeDocument;
use office_sdk::pdf::{EncryptionLevel, PdfDocument, PermissionFlags};
use std::sync::LazyLock;
use uuid::Uuid;

static USER: LazyLock<String> = LazyLock::new(password);
static OWNER: LazyLock<String> = LazyLock::new(password);

fn password() -> String {
    Uuid::new_v4().simple().to_string()
}

/// A password of characters from the Unicode block that starts at `block`.
fn unicode_password(block: u32) -> String {
    Uuid::new_v4()
        .as_bytes()
        .iter()
        .filter_map(|byte| char::from_u32(block + u32::from(byte % 32)))
        .collect()
}

const SECRET: &str = "Quarterly figures stay private";
const LEVELS: [EncryptionLevel; 4] = [
    EncryptionLevel::Rc4_40Bit,
    EncryptionLevel::Rc4_128Bit,
    EncryptionLevel::Aes128Bit,
    EncryptionLevel::Aes256Bit,
];

fn document() -> PdfDocument {
    let mut doc = PdfDocument::new();
    doc.set_title("Private title");
    doc.set_author("Private author");
    doc.add_a4_page().unwrap();
    doc.add_text(0, SECRET, 72.0, 700.0, "Helvetica", 12.0)
        .unwrap();
    doc
}

fn protected(level: EncryptionLevel, user: Option<&str>, owner: Option<&str>) -> PdfDocument {
    let mut doc = document();
    doc.set_encryption_level(level);
    doc.set_password_protection(user, owner);
    doc
}

#[test]
fn every_level_encrypts_the_saved_file() {
    let plain = document().to_bytes().unwrap();
    assert!(!Document::load_mem(&plain).unwrap().is_encrypted());

    for level in LEVELS {
        let bytes = protected(level, Some(&USER), Some(&OWNER))
            .to_bytes()
            .unwrap();
        let locked = Document::load_mem(&bytes).unwrap();
        assert!(locked.is_encrypted(), "{level:?}");
        locked.authenticate_user_password(&USER).unwrap();
        locked.authenticate_owner_password(&OWNER).unwrap();
        for wrong in [String::new(), password()] {
            assert!(locked.authenticate_password(&wrong).is_err(), "{level:?}");
        }
        assert!(locked.authenticate_owner_password(&USER).is_err());
    }
}

#[test]
fn saving_writes_the_encrypted_bytes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("protected.pdf");
    protected(EncryptionLevel::Aes256Bit, Some(&USER), Some(&OWNER))
        .save(&path)
        .unwrap();

    assert!(PdfDocument::from_file(&path).is_err());
    let opened = PdfDocument::from_file_with_password(&path, &USER).unwrap();
    assert!(opened.get_text().unwrap().contains(SECRET));
}

#[test]
fn reading_a_protected_file_needs_a_password() {
    for level in LEVELS {
        let bytes = protected(level, Some(&USER), Some(&OWNER))
            .to_bytes()
            .unwrap();

        let error = PdfDocument::from_bytes(&bytes).unwrap_err().to_string();
        assert!(error.contains("password"), "{error}");
        assert!(PdfDocument::from_bytes_with_password(&bytes, &password()).is_err());

        for password in [&*USER, &*OWNER] {
            let opened = PdfDocument::from_bytes_with_password(&bytes, password).unwrap();
            assert_eq!(opened.title, "Private title");
            assert_eq!(opened.author, "Private author");
            assert!(opened.get_text().unwrap().contains(SECRET));
            assert!(opened.get_document_stats().has_security);
        }
    }
}

#[test]
fn a_password_is_accepted_for_an_unprotected_file() {
    let bytes = document().to_bytes().unwrap();
    let opened = PdfDocument::from_bytes_with_password(&bytes, &USER).unwrap();
    assert!(!opened.get_document_stats().has_security);
}

#[test]
fn a_user_password_alone_never_leaves_an_empty_owner_password() {
    for level in LEVELS {
        for owner in [None, Some("")] {
            let bytes = protected(level, Some(&USER), owner).to_bytes().unwrap();
            let locked = Document::load_mem(&bytes).unwrap();
            assert!(locked.is_encrypted(), "{level:?}");
            assert!(locked.authenticate_password("").is_err(), "{level:?}");
            locked.authenticate_user_password(&USER).unwrap();
        }
    }
}

#[test]
fn an_owner_password_alone_opens_for_reading() {
    for level in LEVELS {
        let bytes = protected(level, None, Some(&OWNER)).to_bytes().unwrap();
        let opened = PdfDocument::from_bytes(&bytes).unwrap();
        assert!(opened.get_text().unwrap().contains(SECRET));
        assert!(opened.get_document_stats().has_security);
        PdfDocument::from_bytes_with_password(&bytes, &OWNER).unwrap();
    }
}

#[test]
fn protection_that_cannot_be_applied_is_an_error() {
    // No usable password.
    for (user, owner) in [(Some(""), None), (None, Some("")), (Some(""), Some(""))] {
        assert!(
            protected(EncryptionLevel::Aes256Bit, user, owner)
                .to_bytes()
                .is_err()
        );
    }
    let mut doc = document();
    doc.security_settings.encryption_enabled = true;
    assert!(doc.to_bytes().is_err());

    let cyrillic = unicode_password(0x0430);
    // Before AES-256, a PDF password can only hold PDFDocEncoding characters.
    for level in &LEVELS[..3] {
        let mixed = format!("{}{cyrillic}", password());
        for (user, owner) in [(&cyrillic, &*OWNER), (&*USER, &cyrillic), (&mixed, &*OWNER)] {
            let error = protected(*level, Some(user), Some(owner))
                .to_bytes()
                .unwrap_err()
                .to_string();
            assert!(error.contains("AES-256"), "{error}");
        }
    }

    // Nothing is left behind on disk.
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("failed.pdf");
    assert!(
        protected(EncryptionLevel::Aes128Bit, Some(&cyrillic), None)
            .save(&path)
            .is_err()
    );
    assert!(!path.exists());
}

#[test]
fn aes_256_accepts_unicode_passwords() {
    let user = unicode_password(0x0430); // Cyrillic
    let owner = unicode_password(0x4E00); // Chinese
    let bytes = protected(EncryptionLevel::Aes256Bit, Some(&user), Some(&owner))
        .to_bytes()
        .unwrap();
    assert!(PdfDocument::from_bytes(&bytes).is_err());
    PdfDocument::from_bytes_with_password(&bytes, &user).unwrap();
    PdfDocument::from_bytes_with_password(&bytes, &owner).unwrap();
}

#[test]
fn permissions_are_written_with_the_password() {
    let permissions = PermissionFlags {
        allow_copy: false,
        allow_modify_contents: false,
        ..PermissionFlags::default()
    };
    for level in LEVELS {
        let mut doc = protected(level, Some(&USER), Some(&OWNER));
        doc.set_permissions(permissions.clone());
        let locked = Document::load_mem(&doc.to_bytes().unwrap()).unwrap();
        let bits = locked
            .get_encrypted()
            .unwrap()
            .get(b"P")
            .unwrap()
            .as_i64()
            .unwrap();
        assert_eq!(bits & (1 << 2), 1 << 2, "printing, {level:?}");
        assert_eq!(bits & (1 << 3), 0, "changing, {level:?}");
        assert_eq!(bits & (1 << 4), 0, "copying, {level:?}");
    }
}

#[test]
fn a_loaded_protected_file_is_not_saved_unprotected_by_accident() {
    let bytes = protected(EncryptionLevel::Aes256Bit, Some(&USER), Some(&OWNER))
        .to_bytes()
        .unwrap();
    let mut opened = PdfDocument::from_bytes_with_password(&bytes, &USER).unwrap();
    assert!(opened.to_bytes().is_err());

    opened.set_password_protection(Some(&password()), Some(&password()));
    assert!(PdfDocument::from_bytes(&opened.to_bytes().unwrap()).is_err());

    opened.set_password_protection(None, None);
    PdfDocument::from_bytes(&opened.to_bytes().unwrap()).unwrap();
}

#[test]
fn extracted_pages_keep_the_protection() {
    let extracted = protected(EncryptionLevel::Aes256Bit, Some(&USER), Some(&OWNER))
        .extract_pages(&[0])
        .unwrap();
    let bytes = extracted.to_bytes().unwrap();
    assert!(PdfDocument::from_bytes(&bytes).is_err());
    PdfDocument::from_bytes_with_password(&bytes, &USER).unwrap();
}
