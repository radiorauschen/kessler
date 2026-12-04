//! This machine's lasting identity on the home network: a P-256 key and a
//! certificate it signed itself, kept in kessler's settings folder, readable
//! by this user alone, never in the abgleich folder. The phone knows the
//! machine by the SHA-256 of the key's `SubjectPublicKeyInfo` — the
//! fingerprint — and by nothing else: no names, no chain, no dates.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};

use super::{hex, unhex};

/// The file in the settings folder.
const FILE: &str = "wlan-identity.json";

/// What the two sides agree to speak inside TLS, chosen by ALPN.
pub const PROTOCOL: &[u8] = b"kessler/3";

/// The DER of a P-256 `SubjectPublicKeyInfo` up to the point, which follows
/// uncompressed: the curve by its name, never spelled out.
const P256_SPKI_HEAD: [u8; 27] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01,
    0x07, 0x03, 0x42, 0x00, 0x04,
];

/// A fingerprint: SHA-256 of the key's `SubjectPublicKeyInfo`.
pub type Fingerprint = [u8; 32];

/// How many earlier fingerprints are remembered, to be taken out of the
/// key file in the abgleich folder whenever it is next written.
const RETIRED_KEPT: usize = 16;

pub struct Identity {
    /// The private key, PKCS#8.
    key: Vec<u8>,
    /// The certificate, DER.
    cert: Vec<u8>,
    pub fingerprint: Fingerprint,
    /// Fingerprints this machine had before, newest last.
    pub retired: Vec<Fingerprint>,
}

impl Identity {
    /// The identity kept in `dir`, made the first time.
    pub fn load_or_make(dir: &Path) -> Result<Identity, String> {
        let file = dir.join(FILE);
        if file.exists() {
            return read(&file);
        }
        let identity = Identity::make(Vec::new())?;
        identity.save(dir)?;
        Ok(identity)
    }

    /// A new key in place of this one: the old fingerprint retired.
    pub fn renew(&self, dir: &Path) -> Result<Identity, String> {
        let mut retired = self.retired.clone();
        retired.push(self.fingerprint);
        let excess = retired.len().saturating_sub(RETIRED_KEPT);
        retired.drain(..excess);
        let identity = Identity::make(retired)?;
        identity.save(dir)?;
        Ok(identity)
    }

    fn make(retired: Vec<Fingerprint>) -> Result<Identity, String> {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).map_err(|e| e.to_string())?;
        Identity::from_key(key.serialize_der(), retired)
    }

    /// The identity of a PKCS#8 P-256 key, with a fresh certificate.
    fn from_key(pkcs8: Vec<u8>, retired: Vec<Fingerprint>) -> Result<Identity, String> {
        let pair = rcgen::KeyPair::try_from(pkcs8.as_slice()).map_err(|e| e.to_string())?;
        let fingerprint = fingerprint_of(&rcgen::PublicKeyData::subject_public_key_info(&pair)).ok_or("not a P-256 key")?;
        let cert = certificate(&pair)?;
        Ok(Identity { key: pkcs8, cert, fingerprint, retired })
    }

    /// The first eight hex digits in two groups, for people to recognise the
    /// machine by: `9cc7 9a61`. A name, not a check.
    pub fn short(&self) -> String {
        short(&self.fingerprint)
    }

    /// The TLS server's settings: TLS 1.3 alone, `kessler/3`, no certificate
    /// asked of the phone, no sessions resumed (each connection shows the
    /// certificate again, for the phone to check).
    pub fn tls(&self) -> Result<Arc<rustls::ServerConfig>, String> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut config = rustls::ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(self.cert.clone())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone())),
            )
            .map_err(|e| e.to_string())?;
        config.alpn_protocols = vec![PROTOCOL.to_vec()];
        config.send_tls13_tickets = 0;
        config.session_storage = Arc::new(rustls::server::NoServerSessionStorage {});
        Ok(Arc::new(config))
    }

    fn save(&self, dir: &Path) -> Result<(), String> {
        let retired: Vec<String> = self.retired.iter().map(|f| format!("\"{}\"", hex(f))).collect();
        let text = format!(
            "{{\"format\":1,\"key\":\"{}\",\"cert\":\"{}\",\"retired\":[{}]}}\n",
            hex(&self.key),
            hex(&self.cert),
            retired.join(",")
        );
        write_private(&dir.join(FILE), text.as_bytes())
    }
}

/// `9cc7 9a61` of a fingerprint.
pub fn short(fingerprint: &Fingerprint) -> String {
    let digits = hex(&fingerprint[..4]);
    format!("{} {}", &digits[..4], &digits[4..])
}

/// The fingerprint of a `SubjectPublicKeyInfo`, if it is a P-256 key's, the
/// only kind taken.
pub fn fingerprint_of(spki: &[u8]) -> Option<Fingerprint> {
    (spki.len() == 91 && spki.starts_with(&P256_SPKI_HEAD)).then(|| Sha256::digest(spki).into())
}

/// A certificate signed by the key itself: `CN=kessler` and no other name,
/// a random serial number, valid as long as a certificate can be.
fn certificate(pair: &rcgen::KeyPair) -> Result<Vec<u8>, String> {
    let mut params = rcgen::CertificateParams::default();
    let mut name = rcgen::DistinguishedName::new();
    name.push(rcgen::DnType::CommonName, "kessler");
    params.distinguished_name = name;
    params.subject_alt_names = Vec::new();
    let mut serial = [0u8; 16];
    rand::RngCore::try_fill_bytes(&mut rand::rngs::OsRng, &mut serial).map_err(|e| e.to_string())?;
    serial[0] = (serial[0] & 0x7f) | 0x40;
    params.serial_number = Some(rcgen::SerialNumber::from_slice(&serial));
    let cert = params.self_signed(pair).map_err(|e| e.to_string())?;
    Ok(cert.der().to_vec())
}

fn read(file: &Path) -> Result<Identity, String> {
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let json = crate::json::Json::parse(&text).ok_or("unreadable")?;
    let key = json.text("key").and_then(unhex).ok_or("unreadable")?;
    let retired = json.list("retired").iter().filter_map(|f| f.as_str().and_then(unhex)).filter_map(|f| Fingerprint::try_from(f).ok()).collect();
    let mut identity = Identity::from_key(key, retired)?;
    if let Some(cert) = json.text("cert").and_then(unhex) {
        if certifies(&cert, &identity.fingerprint) {
            identity.cert = cert;
        }
    }
    Ok(identity)
}

/// Whether a certificate carries the key with this fingerprint: its SPKI
/// appears in it whole.
pub(super) fn certifies(cert: &[u8], fingerprint: &Fingerprint) -> bool {
    cert.windows(91).any(|spki| fingerprint_of(spki).as_ref() == Some(fingerprint))
}

/// A file only this user may read, written whole or not at all.
pub fn write_private(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = file.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let aside = dir.join(format!(".{name}.tmp"));
    let _ = std::fs::remove_file(&aside);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written = options.open(&aside).and_then(|mut f| {
        std::io::Write::write_all(&mut f, bytes)?;
        f.sync_all()
    });
    if let Err(e) = written.and_then(|_| std::fs::rename(&aside, file)) {
        let _ = std::fs::remove_file(&aside);
        return Err(e.to_string());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The machine's key of `docs/sync.md`'s values: d = 60 61 … 7f, and d + 1.
    pub fn agreed(plus: u8) -> Identity {
        let mut d: [u8; 32] = std::array::from_fn(|i| 0x60 + i as u8);
        d[31] += plus;
        let secret = p256::SecretKey::from_slice(&d).unwrap();
        let pkcs8 = p256::pkcs8::EncodePrivateKey::to_pkcs8_der(&secret).unwrap().as_bytes().to_vec();
        Identity::from_key(pkcs8, Vec::new()).unwrap()
    }

    #[test]
    fn the_fingerprint_is_the_agreed_one() {
        let identity = agreed(0);
        let pair = rcgen::KeyPair::try_from(identity.key.as_slice()).unwrap();
        let spki = rcgen::PublicKeyData::subject_public_key_info(&pair);
        assert_eq!(
            hex(&spki),
            "3059301306072a8648ce3d020106082a8648ce3d03010703420004bf97d0ee1866aac6f80826ebadc42f3d81e1b6b8f298f5d3ebe7542b7cb483a7de8f14ddde9aa2e765b2e60ece60cfa1b095683a8f6f62af8bacee7f4dfa18ea"
        );
        assert_eq!(spki.len(), 91);
        assert_eq!(hex(&identity.fingerprint), "9cc79a61219c3cadd63ba1b271cc122ca82e38d507405d55337e8a6d65087029");
        assert_eq!(identity.short(), "9cc7 9a61");
        assert_eq!(hex(&agreed(1).fingerprint), "d95be57a3f9d4cfe8c63c475ee77f431e3fcd91574148d92c9adc1c767066108");
        assert!(certifies(&identity.cert, &identity.fingerprint));
    }

    /// `CN=kessler` and nothing else that names anyone; the curve by name.
    #[test]
    fn the_certificate_names_nobody() {
        let identity = Identity::make(Vec::new()).unwrap();
        let cert = &identity.cert;
        let has = |needle: &[u8]| cert.windows(needle.len()).any(|w| w == needle);
        assert!(has(b"kessler"));
        let names = cert.windows(4).filter(|w| w[0] == 0x06 && w[1] == 0x03 && w[2] == 0x55 && w[3] == 0x04).count();
        assert_eq!(names, 2, "one CN as subject, one as issuer");
        assert!(has(&P256_SPKI_HEAD), "prime256v1 by its name");
        assert!(certifies(cert, &identity.fingerprint));
        let other = Identity::make(Vec::new()).unwrap();
        assert_ne!(identity.fingerprint, other.fingerprint);
    }

    #[test]
    fn it_is_kept_private_and_renewed_with_the_old_one_retired() {
        let dir = std::env::temp_dir().join(format!("kessler-identity-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = Identity::load_or_make(&dir).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(FILE)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let again = Identity::load_or_make(&dir).unwrap();
        assert_eq!(again.fingerprint, first.fingerprint);
        assert_eq!(again.cert, first.cert, "the certificate kept as well");
        let renewed = first.renew(&dir).unwrap();
        assert_ne!(renewed.fingerprint, first.fingerprint);
        assert_eq!(renewed.retired, vec![first.fingerprint]);
        let read = Identity::load_or_make(&dir).unwrap();
        assert_eq!(read.fingerprint, renewed.fingerprint);
        assert_eq!(read.retired, vec![first.fingerprint]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
