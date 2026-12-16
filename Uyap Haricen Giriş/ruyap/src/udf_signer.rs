//! UDF e-imza köprüsü (ofis tarafı)
//! --------------------------------
//! İstemci tarayıcıdan gelen bir `.udf` (ya da düz `content.xml`) belgesini, ofis makinesine
//! TAKILI e-imza KARTIYLA (PKCS#11) HEADLESS olarak imzalar ve imzalı `.udf`'i geri döndürür.

use std::fmt;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::akis_pkcs11;
use crate::akis_pkcs11 as PyKCS11;
use crate::akis_pkcs11::{AttrValue, Mechanism, PyKCS11Lib, TemplateVal};
use crate::cades;
use crate::udf_converter;

pub const _PKCS11_CANDIDATES: &[&str] = &[
    "akisp11.dll",
    "etpkcs11.dll",
    "libakisp11.so",
    "akisp11_64.dll",
];

pub const CONVERTIBLE_EXTS: &[&str] = &[".docx", ".doc", ".pdf"];

#[derive(Debug, Clone)]
pub struct SignError(pub String);

impl fmt::Display for SignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for SignError {}

pub fn _diag(body: &[u8]) -> String {
    let n = body.len();
    let head = &body[..n.min(16)];
    let hexs: Vec<String> = head.iter().map(|b| format!("{:02x}", b)).collect();
    let hexs = hexs.join(" ");
    let mut txt = String::with_capacity(head.len());
    for &b in head {
        let ch = b as char;
        if ch == '\n' {
            txt.push_str("\\n");
        } else if ch == '\r' {
            txt.push_str("\\r");
        } else {
            txt.push(ch);
        }
    }
    let trimmed_start = {
        let mut s = body;
        while !s.is_empty() && s[0].is_ascii_whitespace() {
            s = &s[1..];
        }
        s
    };
    let lower5: String = trimmed_start
        .iter()
        .take(5)
        .map(|b| (*b as char).to_ascii_lowercase())
        .collect();
    let lower6: String = trimmed_start
        .iter()
        .take(6)
        .map(|b| (*b as char).to_ascii_lowercase())
        .collect();

    let kind = if body.starts_with(b"PK") {
        "ZIP/PK"
    } else if lower5.starts_with("<!doc") || lower6.starts_with("<html") {
        "HTML"
    } else if body.first().is_some_and(|&b| b == b'{' || b == b'[') {
        "JSON"
    } else if body.starts_with(b"%PDF") {
        "PDF"
    } else {
        "?"
    };
    format!(
        "boyut={} bayt, ilk16=[{}] ('{}'), tür≈{}",
        n, hexs, txt, kind
    )
}

pub fn _detect_pkcs11_lib() -> Option<String> {
    if let Ok(env) = std::env::var("UYAP_PKCS11_LIB") {
        if !env.is_empty() && Path::new(&env).exists() {
            return Some(env);
        }
    }
    let win = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let search_dirs = [
        Path::new(&win).join("System32"),
        Path::new(&win).join("SysWOW64"),
        Path::new("/usr/lib").to_path_buf(),
        Path::new("/usr/local/lib").to_path_buf(),
        Path::new("/usr/lib/x86_64-linux-gnu").to_path_buf(),
    ];
    for d in &search_dirs {
        for name in _PKCS11_CANDIDATES {
            let p = d.join(name);
            if p.exists() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    None
}

// ── Kart iş parçacığı ────────────────────────────────────────────────────────────────────────────
//
// Ölçüm (19.11.2026, AKIS kart): sürücüyü her imzada yükleyip bırakmak kartı baştan okutuyordu (oturum +
// sertifika ~0,4–0,55 sn) ve yeniden yüklemede takılabiliyordu; Python sürümü (ctypes) DLL'i süreç boyunca
// tutar. `C_CloseSession` ise her iki dilde ~1 sn (sürücü).
// Bu yüzden: bütün kart işleri TEK bir iş parçacığında, sürücü bir kez yüklenip hiç bırakılmadan yapılır
// (AKIS `C_Initialize(NULL)` ile açılır → çağrılar sıralı olmalı; tek iş parçacığı bunu garanti eder). İmza
// hazır olunca sonuç hemen döner; oturum kapatma ondan SONRA yapılır, sıradaki iş onu bekler.

/// Kart işinin sonucu: (sertifika DER, imzalı öznitelikler, ham imza, ECDSA mı).
type KartImzasi = (Vec<u8>, Vec<u8>, Vec<u8>, bool);

/// İmzalayacak avukatın kimliği (çok avukat, 13.12.2026). PKCS#11 tarafında kartı seçen **yalnız `seri`dir**
/// (sertifika seri numarası, ondalık; `cades::parse_cert_summary().serial_decimal`). `sertifika_id` 5975 e-imza
/// istemcisinin `certificateId`'sidir; PKCS#11'de karşılığı yok, yalnız günlük/teşhis için taşınır.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Imzaci {
    pub seri: Option<String>,
    pub sertifika_id: Option<String>,
    /// Hata iletileri için ("Av. X'in kartı bulunamadı").
    pub ad: Option<String>,
}

impl Imzaci {
    pub fn seri_ile(seri: &str) -> Self {
        Self { seri: Some(seri.to_string()), ..Default::default() }
    }
    fn ad_metni(&self) -> String {
        match self.ad.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
            Some(a) => format!("Av. {a}"),
            None => "İmzalayacak avukat".to_string(),
        }
    }
    /// İyelik biçimi: "Av. X'in" / "İmzalayacak avukatın" (Türkçe ek sesli uyumuna bakılmaz; ad + 'in).
    fn sahiplik(&self) -> String {
        match self.ad.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
            Some(a) => format!("Av. {a}'in"),
            None => "İmzalayacak avukatın".to_string(),
        }
    }
    /// Boşluksuz, baştaki sıfırları atılmış seri (yoksa None).
    fn seri_norm(&self) -> Option<String> {
        self.seri.as_deref().and_then(seri_normallestir)
    }
}

/// Seri numarasını karşılaştırma biçimine getirir: boşluk atılır, baştaki sıfırlar silinir. Ondalık değilse None.
pub fn seri_normallestir(s: &str) -> Option<String> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let k = t.trim_start_matches('0');
    Some(if k.is_empty() { "0".to_string() } else { k.to_string() })
}

/// Bu önekle başlayan imza hatası: PIN karta gitti ve kart reddetti (ya da kart kilitli). Çağıran o avukatın
/// oturumunu kilitler; kendiliğinden yeniden denenmez (kart birkaç yanlış PIN'de kilitlenir).
pub const PIN_RED_ONEKI: &str = "[PIN reddedildi] ";

pub fn pin_reddedildi_mi(hata: &str) -> bool {
    hata.contains(PIN_RED_ONEKI)
}

/// Kart girişleri (5975 üzerinden UYAP girişi) ile PKCS#11 imzaları **tek sırada** yürüsün diye ortak kilit.
/// PKCS#11 işleri zaten tek iş parçacığında ([`kart_kuyrugu`]); bu kilit 5975'e giden PIN'li imza isteğini de aynı
/// sıraya sokar. Yalnız kart adımında tutulur (ağ adımlarında değil).
pub fn kart_sirasi() -> &'static std::sync::Mutex<()> {
    static K: std::sync::Mutex<()> = std::sync::Mutex::new(());
    &K
}

/// Bir yuvadaki kartın PIN'siz okunan bir sertifikası (seçim için özet).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YuvaSertifikasi {
    /// Ondalık seri (DER çözülemediyse None: hiçbir istekle eşleşmez).
    pub seri: Option<String>,
    /// KeyUsage imzaya (digitalSignature / nonRepudiation) izin veriyor mu.
    pub imza_icin: bool,
}

/// Takılı bir kartın (yuva) sertifikaları. Açılamayan yuva da boş listeyle yer alır: kart sayısı doğru kalsın.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YuvaOzeti {
    pub sertifikalar: Vec<YuvaSertifikasi>,
}

/// Hangi yuvadaki hangi sertifikayla imzalanacağını seçer (saf; donanımsız sınanır). PIN bu seçimden ÖNCE hiçbir
/// karta gönderilmez.
///
/// - Seri biliniyorsa: seri numarası tutan sertifika **tek bir** yuvada olmalı; yoksa "kartı bulunamadı". Yedek seçim
///   (ilk yuva / ilk sertifika) yok.
/// - Seri bilinmiyorsa (eski tek kartlı kullanım; avukatın serisi henüz öğrenilmedi): yalnız **tam bir** kart takılıysa
///   o kartın imza sertifikası (yoksa ilk sertifikası) seçilir. Birden çok kart varsa hangisinin olduğu bilinemez →
///   hata (yanlış karta PIN gidip kartı kilitlemesin).
pub fn yuva_sec(yuvalar: &[YuvaOzeti], imzaci: &Imzaci) -> Result<(usize, usize), String> {
    let kim = imzaci.sahiplik();
    if yuvalar.is_empty() {
        return Err("Kartı olan okuyucu bulunamadı. E-imza kartı takılı mı?".to_string());
    }
    if let Some(seri) = imzaci.seri_norm() {
        let mut eslesen: Vec<(usize, usize)> = Vec::new();
        for (i, y) in yuvalar.iter().enumerate() {
            for (j, s) in y.sertifikalar.iter().enumerate() {
                if s.seri.as_deref().and_then(seri_normallestir).as_deref() == Some(seri.as_str()) {
                    eslesen.push((i, j));
                }
            }
        }
        let mut yuva_no: Vec<usize> = eslesen.iter().map(|(i, _)| *i).collect();
        yuva_no.dedup();
        return match yuva_no.len() {
            0 => Err(format!(
                "{kim} kartı bulunamadı (sertifika seri no {seri}; takılı {} kart tarandı). PIN hiçbir karta gönderilmedi.",
                yuvalar.len()
            )),
            1 => eslesen
                .iter()
                .find(|(i, j)| yuvalar[*i].sertifikalar[*j].imza_icin)
                .copied()
                .ok_or_else(|| format!("{kim} kartındaki sertifika (seri no {seri}) imza için değil. PIN gönderilmedi.")),
            _ => Err(format!(
                "{kim} sertifikası (seri no {seri}) birden çok kartta görünüyor; hangisi olduğu bilinemedi. PIN gönderilmedi."
            )),
        };
    }
    if yuvalar.len() > 1 {
        return Err(format!(
            "{} kart takılı ama {} sertifika seri numarası bilinmiyor; yanlış karta PIN gitmesin diye imza yapılmadı. \
             Avukatın UYAP girişini yenileyin ya da yalnız onun kartını takılı bırakın.",
            yuvalar.len(),
            kim
        ));
    }
    let y = &yuvalar[0];
    if y.sertifikalar.is_empty() {
        return Err("Kartta sertifika bulunamadı.".to_string());
    }
    let j = y.sertifikalar.iter().position(|s| s.imza_icin).unwrap_or(0);
    Ok((0, j))
}

/// PIN girilmeden önce kalan hak denetimi: kart kilitli, son hak ya da hak azalmışsa PIN denenmez.
pub fn pin_denenebilir(t: &akis_pkcs11::TokenInfo, imzaci: &Imzaci) -> Result<(), String> {
    let kim = imzaci.sahiplik();
    if t.pin_locked() {
        return Err(format!(
            "{kim} kartının PIN'i kilitli (kart: {}). PUK ile açılmalı; PIN denenmedi.",
            t.label
        ));
    }
    if t.pin_final_try() {
        return Err(format!(
            "{kim} kartında SON PIN hakkı kaldı (kart: {}). Yanlış bir deneme kartı kilitler; PIN otomatik denenmedi. \
             PIN'i doğrulayıp kartı UYAP'ın kendi e-imza uygulamasıyla açın.",
            t.label
        ));
    }
    if t.pin_count_low() {
        return Err(format!(
            "{kim} kartında önceki yanlış PIN denemeleri yüzünden kalan hak azaldı (kart: {}). PIN otomatik denenmedi; \
             PIN'i doğrulayın.",
            t.label
        ));
    }
    Ok(())
}

/// Karttan PIN'siz okunan sertifika (avukat ekleme / girişte seri bulma için).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KartSertifikasi {
    pub yuva: usize,
    pub kart_etiketi: String,
    pub kart_seri: String,
    pub seri: Option<String>,
    pub cn: Option<String>,
    /// Konu serialNumber (nitelikli sertifikada TCKN).
    pub tckn: Option<String>,
    pub imza_icin: bool,
}

enum KartIsi {
    Imza { content_xml: Vec<u8>, pin: String, imzaci: Imzaci, cevap: std::sync::mpsc::Sender<Result<KartImzasi, SignError>> },
    KartVar { cevap: std::sync::mpsc::Sender<bool> },
    Liste { cevap: std::sync::mpsc::Sender<Result<Vec<KartSertifikasi>, SignError>> },
}

fn kart_kuyrugu() -> &'static std::sync::Mutex<std::sync::mpsc::Sender<KartIsi>> {
    static K: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<KartIsi>>> = std::sync::OnceLock::new();
    K.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<KartIsi>();
        std::thread::Builder::new()
            .name("e-imza-kart".into())
            .spawn(move || {
                let mut kitaplik: Option<PyKCS11Lib> = None;
                for is_ in rx {
                    match is_ {
                        KartIsi::KartVar { cevap } => {
                            let var = kitaplik_yukle(&mut kitaplik)
                                .ok()
                                .and_then(|p| p.getSlotList(true).ok())
                                .is_some_and(|s| !s.is_empty());
                            let _ = cevap.send(var);
                        }
                        KartIsi::Imza { content_xml, pin, imzaci, cevap } => {
                            let (sonuc, oturumlar) = match kitaplik_yukle(&mut kitaplik) {
                                Ok(p) => kartla_imzala(p, &content_xml, &pin, &imzaci),
                                Err(e) => (Err(e), Vec::new()),
                            };
                            let _ = cevap.send(sonuc);
                            // Sonuç gitti; kapatma (~1 sn/oturum) sıradaki işten önce, kullanıcıyı bekletmeden.
                            for s in oturumlar {
                                s.logout();
                                s.closeSession();
                            }
                        }
                        KartIsi::Liste { cevap } => {
                            let (sonuc, oturumlar) = match kitaplik_yukle(&mut kitaplik) {
                                Ok(p) => kart_listesi(p),
                                Err(e) => (Err(e), Vec::new()),
                            };
                            let _ = cevap.send(sonuc);
                            for s in oturumlar {
                                s.closeSession();
                            }
                        }
                    }
                }
            })
            .expect("e-imza iş parçacığı başlatılamadı");
        std::sync::Mutex::new(tx)
    })
}

/// Sürücüyü ilk kullanımda yükler; sonra hep aynısını verir (bırakılmaz). Yükleme başarısızsa sonraki
/// işte yeniden denenir.
fn kitaplik_yukle(k: &mut Option<PyKCS11Lib>) -> Result<&PyKCS11Lib, SignError> {
    if k.is_none() {
        let lib = _detect_pkcs11_lib().ok_or_else(|| {
            SignError(
                "Kart sürücüsü (PKCS#11 DLL: akisp11.dll/etpkcs11.dll) bulunamadı. UYAP_PKCS11_LIB ortam değişkeniyle yolu belirtebilirsiniz.".to_string(),
            )
        })?;
        let mut p = PyKCS11Lib::new();
        p.load(&lib).map_err(|e| SignError(format!("PKCS#11 modülü yüklenemedi: {}", e)))?;
        *k = Some(p);
    }
    Ok(k.as_ref().expect("yüklendi"))
}

fn kart_isi_gonder(is_: KartIsi) -> Result<(), SignError> {
    kart_kuyrugu()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .send(is_)
        .map_err(|_| SignError("E-imza iş parçacığı çalışmıyor; programı yeniden başlatın.".to_string()))
}

/// Ofis makinesine takılı, sertifikası olan bir kart var mı? (headless ön kontrol)
pub fn card_present() -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    kart_isi_gonder(KartIsi::KartVar { cevap: tx }).is_ok() && rx.recv().unwrap_or(false)
}

/// Takılı bütün kartların sertifikaları, PIN'siz (herkese açık nesneler). Hiçbir karta PIN gönderilmez.
pub fn kart_sertifikalari() -> Result<Vec<KartSertifikasi>, SignError> {
    let _sira = kart_sirasi().lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = std::sync::mpsc::channel();
    kart_isi_gonder(KartIsi::Liste { cevap: tx })?;
    rx.recv().map_err(|_| SignError("E-imza iş parçacığı yanıt vermedi.".to_string()))?
}

/// 5975'in verdiği sertifikayı (TCKN / ad) karttan PIN'siz okunanlarla eşleştirip seri numarasını bulur (saf).
/// Önce TCKN, sonra ad; ikisinde de yalnız **tek** eşleşme kabul edilir (belirsizse None).
pub fn seri_eslestir(tckn: Option<&str>, ad: Option<&str>, kartlar: &[KartSertifikasi]) -> Option<String> {
    let tek = |v: Vec<&KartSertifikasi>| -> Option<String> {
        let mut seriler: Vec<String> = v.iter().filter_map(|k| k.seri.clone()).collect();
        seriler.sort();
        seriler.dedup();
        if seriler.len() == 1 { seriler.pop() } else { None }
    };
    if let Some(t) = tckn.map(str::trim).filter(|t| !t.is_empty()) {
        let v: Vec<&KartSertifikasi> = kartlar
            .iter()
            .filter(|k| k.imza_icin && k.tckn.as_deref().is_some_and(|x| x.trim().ends_with(t)))
            .collect();
        if !v.is_empty() {
            return tek(v);
        }
    }
    let ad_k = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase();
    let a = ad.map(ad_k).filter(|a| !a.is_empty())?;
    tek(kartlar.iter().filter(|k| k.imza_icin && k.cn.as_deref().map(ad_k).as_deref() == Some(a.as_str())).collect())
}

pub fn _p1363_to_der(sig: &[u8]) -> Vec<u8> {
    let n = sig.len() / 2;
    let r = cades::integer_be(&sig[..n]);
    let s = cades::integer_be(&sig[n..]);
    cades::seq(&[&r, &s])
}

pub fn _make_sign_sgn(
    content_xml: &[u8],
    pin: &str,
    imzaci: &Imzaci,
) -> Result<Vec<u8>, SignError> {
    if pin.is_empty() {
        return Err(SignError(
            "Kart PIN'i bulunamadı (ofis henüz giriş yapmamış olabilir).".to_string(),
        ));
    }
    let (cert_der, signed_attrs, mut signature, is_ecdsa) = {
        // Girişlerle aynı sıra: 5975'e PIN giderken karta PKCS#11 ile PIN gitmesin.
        let _sira = kart_sirasi().lock().unwrap_or_else(|e| e.into_inner());
        let (tx, rx) = std::sync::mpsc::channel();
        kart_isi_gonder(KartIsi::Imza {
            content_xml: content_xml.to_vec(),
            pin: pin.to_string(),
            imzaci: imzaci.clone(),
            cevap: tx,
        })?;
        rx.recv().map_err(|_| SignError("E-imza iş parçacığı yanıt vermedi.".to_string()))??
    };
    if is_ecdsa && signature.len() % 2 == 0 {
        signature = _p1363_to_der(&signature);
    }
    cades::build_cms(content_xml, &cert_der, &signed_attrs, &signature, is_ecdsa)
        .map_err(SignError)
}

/// Bir yuvanın PIN'siz okunmuş sertifikaları: (DER, CKA_ID).
type YuvaHam = Vec<(Vec<u8>, Vec<u8>)>;

/// Takılı her kartı PIN'siz tarar (yalnız herkese açık sertifika nesneleri). Her yuva için açılan oturum (açılamadıysa
/// None) ve ham sertifikalar döner; açılamayan yuva boş listeyle yer alır (kart sayısı doğru kalsın).
fn yuvalari_tara(
    pkcs11: &PyKCS11Lib,
    slots: &[akis_pkcs11::CK_ULONG],
) -> Vec<(Option<akis_pkcs11::Session>, YuvaHam)> {
    let mut out = Vec::with_capacity(slots.len());
    for &slot in slots {
        let s = match pkcs11.openSession(slot, PyKCS11::CKF_SERIAL_SESSION) {
            Ok(s) => s,
            Err(e) => {
                println!("[e-imza] yuva {slot} açılamadı (PIN gönderilmedi): {e}");
                out.push((None, Vec::new()));
                continue;
            }
        };
        let mut ham = Vec::new();
        if let Ok(certs) = s.findObjects(&[(PyKCS11::CKA_CLASS, TemplateVal::Ulong(PyKCS11::CKO_CERTIFICATE))]) {
            for c in certs {
                if let Ok(a) = s.getAttributeValue(c, &[PyKCS11::CKA_VALUE, PyKCS11::CKA_ID]) {
                    ham.push((a[0].as_bytes().to_vec(), a[1].as_bytes().to_vec()));
                }
            }
        }
        out.push((Some(s), ham));
    }
    out
}

fn yuva_ozeti(ham: &YuvaHam) -> YuvaOzeti {
    YuvaOzeti {
        sertifikalar: ham
            .iter()
            .map(|(der, _)| match cades::parse_cert_summary(der) {
                Ok(o) => YuvaSertifikasi { seri: Some(o.serial_decimal), imza_icin: o.key_usage_ok },
                // Çözülemeyen sertifika: seri yok → hiçbir avukatla eşleşmez (eski tek kart durumunda seçilebilir).
                Err(_) => YuvaSertifikasi { seri: None, imza_icin: true },
            })
            .collect(),
    }
}

/// Kart iş parçacığında: bütün kartları PIN'siz tara → kartı seriyle seç → kalan PIN hakkına bak → YALNIZ o karta
/// giriş → imza. Açılan bütün oturumlar kapatılmak üzere döner.
fn kartla_imzala(
    pkcs11: &PyKCS11Lib,
    content_xml: &[u8],
    pin: &str,
    imzaci: &Imzaci,
) -> (Result<KartImzasi, SignError>, Vec<akis_pkcs11::Session>) {
    let slots = match pkcs11.getSlotList(true) {
        Ok(s) => s,
        Err(e) => return (Err(SignError(format!("Slot listesi alınamadı: {}", e))), Vec::new()),
    };
    if slots.is_empty() {
        return (Err(SignError("Kartı olan okuyucu bulunamadı. E-imza kartı takılı mı?".to_string())), Vec::new());
    }
    let taranan = yuvalari_tara(pkcs11, &slots);
    let ozetler: Vec<YuvaOzeti> = taranan.iter().map(|(_, h)| yuva_ozeti(h)).collect();
    let secim = yuva_sec(&ozetler, imzaci);
    let mut oturumlar: Vec<akis_pkcs11::Session> = Vec::new();
    let mut secilen: Option<(akis_pkcs11::Session, Vec<u8>, Vec<u8>, akis_pkcs11::CK_ULONG)> = None;
    for (i, (s, ham)) in taranan.into_iter().enumerate() {
        let Some(s) = s else { continue };
        match secim {
            Ok((yi, sj)) if yi == i => {
                let (der, id) = ham[sj].clone();
                secilen = Some((s, der, id, slots[i]));
            }
            _ => oturumlar.push(s),
        }
    }
    let (yi, _) = match secim {
        Ok(v) => v,
        Err(e) => return (Err(SignError(e)), oturumlar),
    };
    let Some((session, cert_der, cid, slot)) = secilen else {
        return (Err(SignError(format!("Seçilen kartın oturumu açılamadı (yuva {yi}); PIN gönderilmedi."))), oturumlar);
    };
    let eski_tek_kart = imzaci.seri_norm().is_none();

    // PIN'den önce kalan hak. Bilgi okunamazsa (sürücüde yok) PIN denenir; eşleşme zaten seriyle doğrulandı.
    match pkcs11.getTokenInfo(slot) {
        Ok(t) => {
            if let Err(e) = pin_denenebilir(&t, imzaci) {
                oturumlar.push(session);
                return (Err(SignError(e)), oturumlar);
            }
        }
        Err(e) => println!("[e-imza] kart bilgisi okunamadı ({e}); kalan PIN hakkı bilinmiyor."),
    }

    let sign_result: Result<KartImzasi, SignError> = (|| {
        if let Err(e) = session.login_user(pin) {
            let kod = (e.value as u64 & 0xFFFF_FFFF) as akis_pkcs11::CK_ULONG;
            if kod != akis_pkcs11::CKR_USER_ALREADY_LOGGED_IN {
                let neden = match kod {
                    akis_pkcs11::CKR_PIN_INCORRECT => "PIN yanlış",
                    akis_pkcs11::CKR_PIN_LOCKED => "kartın PIN'i kilitli",
                    akis_pkcs11::CKR_PIN_EXPIRED => "PIN'in süresi dolmuş",
                    akis_pkcs11::CKR_PIN_INVALID | akis_pkcs11::CKR_PIN_LEN_RANGE => "PIN biçimi geçersiz",
                    _ => "karta giriş yapılamadı",
                };
                return Err(SignError(format!(
                    "{PIN_RED_ONEKI}{}: {neden}. Kart kilitlenmesin diye bu avukatla otomatik yeniden denenmeyecek. Detay: {e}",
                    imzaci.ad_metni()
                )));
            }
        }

        let (signed_attrs, _, _) =
            cades::to_be_signed(content_xml, &cert_der, None).map_err(SignError)?;

        let mut priv_keys = if cid.is_empty() {
            Vec::new()
        } else {
            session
                .findObjects(&[
                    (
                        PyKCS11::CKA_CLASS,
                        TemplateVal::Ulong(PyKCS11::CKO_PRIVATE_KEY),
                    ),
                    (PyKCS11::CKA_ID, TemplateVal::Bytes(cid.clone())),
                ])
                .unwrap_or_default()
        };
        // Sertifikaya bağlı anahtar bulunamadıysa ilk anahtar YALNIZ eski tek kart durumunda (seri bilinmiyor) denenir;
        // avukat belliyken başka anahtarla imza atılmaz.
        if priv_keys.is_empty() && eski_tek_kart {
            priv_keys = session
                .findObjects(&[(
                    PyKCS11::CKA_CLASS,
                    TemplateVal::Ulong(PyKCS11::CKO_PRIVATE_KEY),
                )])
                .unwrap_or_default();
        }
        if priv_keys.is_empty() {
            return Err(SignError(format!(
                "{} kartında sertifikaya bağlı özel anahtar bulunamadı.",
                imzaci.sahiplik()
            )));
        }
        let priv_key = priv_keys[0];
        let ktype_attrs = session
            .getAttributeValue(priv_key, &[PyKCS11::CKA_KEY_TYPE])
            .map_err(|e| SignError(format!("Anahtar türü okunamadı: {}", e)))?;
        let ktype = match ktype_attrs.first() {
            Some(AttrValue::Ulong(Some(v))) => *v,
            _ => PyKCS11::CKK_RSA,
        };
        let is_ecdsa = ktype == PyKCS11::CKK_ECDSA || ktype == PyKCS11::CKK_EC;

        let h = Sha256::digest(&signed_attrs);
        let (to_sign, mech) = if is_ecdsa {
            (h.to_vec(), Mechanism::new(PyKCS11::CKM_ECDSA, None))
        } else {
            let prefix: [u8; 19] = [
                0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04,
                0x02, 0x01, 0x05, 0x00, 0x04, 0x20,
            ];
            let mut v = Vec::with_capacity(prefix.len() + h.len());
            v.extend_from_slice(&prefix);
            v.extend_from_slice(&h);
            (v, Mechanism::new(PyKCS11::CKM_RSA_PKCS, None))
        };

        let signature = session
            .sign(priv_key, &to_sign, &mech)
            .map_err(|e| SignError(format!("İmzalama başarısız: {}", e)))?;

        Ok((cert_der, signed_attrs, signature, is_ecdsa))
    })();

    oturumlar.push(session);
    (sign_result, oturumlar)
}

/// Kart iş parçacığında: takılı bütün kartların sertifikaları, PIN'siz. Oturumlar kapatılmak üzere döner.
fn kart_listesi(pkcs11: &PyKCS11Lib) -> (Result<Vec<KartSertifikasi>, SignError>, Vec<akis_pkcs11::Session>) {
    let slots = match pkcs11.getSlotList(true) {
        Ok(s) => s,
        Err(e) => return (Err(SignError(format!("Slot listesi alınamadı: {}", e))), Vec::new()),
    };
    let mut liste = Vec::new();
    let mut oturumlar = Vec::new();
    for (i, (s, ham)) in yuvalari_tara(pkcs11, &slots).into_iter().enumerate() {
        let token = pkcs11.getTokenInfo(slots[i]).unwrap_or_default();
        for (der, _) in &ham {
            let ozet = cades::parse_cert_summary(der).ok();
            let konu = cades::sertifika_konusu(der).unwrap_or_default();
            liste.push(KartSertifikasi {
                yuva: i,
                kart_etiketi: token.label.clone(),
                kart_seri: token.serial.clone(),
                seri: ozet.as_ref().map(|o| o.serial_decimal.clone()),
                cn: konu.cn,
                tckn: konu.seri_no,
                imza_icin: ozet.map(|o| o.key_usage_ok).unwrap_or(true),
            });
        }
        if let Some(s) = s {
            oturumlar.push(s);
        }
    }
    (Ok(liste), oturumlar)
}

fn _sign_content(
    content_xml: &[u8],
    imzaci: &Imzaci,
    pin: &str,
    preserved: &[(String, Vec<u8>)],
) -> Result<Vec<u8>, SignError> {
    let sgn = _make_sign_sgn(content_xml, pin, imzaci)?;

    let mut out = Cursor::new(Vec::new());
    {
        let mut zout = ZipWriter::new(&mut out);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut has_content = false;
        for (name, data) in preserved {
            if name != "sign.sgn" {
                if name == "content.xml" {
                    has_content = true;
                }
                zout.start_file(name, opts)
                    .map_err(|e| SignError(format!("ZIP yazma hatası: {}", e)))?;
                zout.write_all(data)
                    .map_err(|e| SignError(format!("ZIP yazma hatası: {}", e)))?;
            }
        }
        if !has_content {
            zout.start_file("content.xml", opts)
                .map_err(|e| SignError(format!("ZIP yazma hatası: {}", e)))?;
            zout.write_all(content_xml)
                .map_err(|e| SignError(format!("ZIP yazma hatası: {}", e)))?;
        }
        zout.start_file("sign.sgn", opts)
            .map_err(|e| SignError(format!("ZIP yazma hatası: {}", e)))?;
        zout.write_all(&sgn)
            .map_err(|e| SignError(format!("ZIP yazma hatası: {}", e)))?;
        zout.finish()
            .map_err(|e| SignError(format!("ZIP bitirme hatası: {}", e)))?;
    }
    Ok(out.into_inner())
}

fn trim_ascii_start(b: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    &b[i..]
}

fn starts_with_ignore_ascii_case(haystack: &[u8], needle: &[u8]) -> bool {
    if haystack.len() < needle.len() {
        return false;
    }
    haystack[..needle.len()].eq_ignore_ascii_case(needle)
}

fn contains_ignore_ascii_case(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

pub fn sign_udf_bytes(
    udf_bytes: &[u8],
    imzaci: &Imzaci,
    pin: &str,
) -> Result<Vec<u8>, SignError> {
    if pin.is_empty() {
        return Err(SignError(
            "Kart PIN'i bulunamadı (ofis henüz giriş yapmamış olabilir).".to_string(),
        ));
    }

    let head = trim_ascii_start(udf_bytes);
    if !udf_bytes.starts_with(b"PK") && starts_with_ignore_ascii_case(head, b"<?xml") {
        return _sign_content(udf_bytes, imzaci, pin, &[]);
    }

    let mut zin = match ZipArchive::new(Cursor::new(udf_bytes)) {
        Ok(z) => z,
        Err(_) => {
            let first64 = &udf_bytes[..udf_bytes.len().min(64)];
            let first256 = &udf_bytes[..udf_bytes.len().min(256)];
            if first64.contains(&b'<')
                && (contains_ignore_ascii_case(first64, b"<?xml")
                    || contains_ignore_ascii_case(first256, b"<template"))
            {
                return _sign_content(udf_bytes, imzaci, pin, &[]);
            }
            return Err(SignError(format!(
                "Geçersiz UDF: ZIP olarak açılamadı. ({})",
                _diag(udf_bytes)
            )));
        }
    };

    let mut has_content_xml = false;
    for i in 0..zin.len() {
        if let Ok(f) = zin.by_index(i) {
            if f.name() == "content.xml" {
                has_content_xml = true;
                break;
            }
        }
    }
    if !has_content_xml {
        return Err(SignError(
            "UDF içinde content.xml bulunamadı; bu bir UYAP belgesi olmayabilir.".to_string(),
        ));
    }

    let mut content = Vec::new();
    let mut preserved: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zin.len() {
        let mut f = zin
            .by_index(i)
            .map_err(|e| SignError(format!("UDF okuma hatası: {}", e)))?;
        let name = f.name().to_string();
        if name == "sign.sgn" {
            continue;
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data)
            .map_err(|e| SignError(format!("UDF girdi okuma hatası: {}", e)))?;
        if name == "content.xml" {
            content = data.clone();
        }
        preserved.push((name, data));
    }

    _sign_content(&content, imzaci, pin, &preserved)
}

fn _convert_to_content_xml(body: &[u8], ext: &str) -> Result<Vec<u8>, SignError> {
    let dir = std::env::temp_dir();
    let fname = format!("ruyap_conv_{}{}", std::process::id(), ext);
    let path = dir.join(fname);
    std::fs::write(&path, body)
        .map_err(|e| SignError(format!("Geçici dosya yazılamadı: {}", e)))?;
    let res = udf_converter::convert_to_udf_xml(&path.to_string_lossy())
        .map_err(|e| SignError(format!("Belge UDF'ye çevrilemedi: {}", e)));
    let _ = std::fs::remove_file(&path);
    res
}

pub fn sign_document(
    body: &[u8],
    filename_or_ext: &str,
    imzaci: &Imzaci,
    pin: &str,
) -> Result<Vec<u8>, SignError> {
    if pin.is_empty() {
        return Err(SignError(
            "Kart PIN'i bulunamadı (ofis henüz giriş yapmamış olabilir).".to_string(),
        ));
    }
    if body.is_empty() {
        return Err(SignError("Boş belge.".to_string()));
    }

    let name = filename_or_ext.trim().to_lowercase();
    let ext = if name.starts_with('.') && !name[1..].contains('.') {
        name.clone()
    } else {
        Path::new(&name)
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| format!(".{}", s))
            .unwrap_or_default()
    };

    let looks_xml = starts_with_ignore_ascii_case(trim_ascii_start(body), b"<?xml");
    if ext == ".udf" || (ext.is_empty() && (body.starts_with(b"PK") || looks_xml)) {
        return sign_udf_bytes(body, imzaci, pin);
    }
    if CONVERTIBLE_EXTS.contains(&ext.as_str()) {
        let content_xml = _convert_to_content_xml(body, &ext)?;
        return _sign_content(&content_xml, imzaci, pin, &[]);
    }
    Err(SignError(format!(
        "Desteklenmeyen dosya türü: {} — yalnızca .udf, .docx, .doc, .pdf kabul edilir. ({})",
        if ext.is_empty() { "?" } else { &ext },
        _diag(body)
    )))
}

/// İmza adımlarının süre ölçümü (elle, PIN'siz; karta giriş yapılmaz):
///   OLCUM_PDF=<pdf> OLCUM_UDF=<udf> cargo test --release --lib -- udf_signer::olcum --ignored --nocapture
#[cfg(test)]
mod olcum {
    use super::*;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn imza_adim_sureleri() {
        // Yeni tasarım: sürücü bir kez yüklenir; kullanıcının beklediği kısım (oturum → sertifika) ile sonradan
        // yapılan kapatma ayrı ölçülür. (İmza ve giriş PIN ister; ölçülmez.)
        let t = Instant::now();
        let mut p = PyKCS11Lib::new();
        p.load(&_detect_pkcs11_lib().expect("kart sürücüsü yok")).expect("yükleme");
        println!("RUST sürücü yükle (bir kez): {:?}", t.elapsed());
        for tur in 1..=3 {
            let t0 = Instant::now();
            let slots = p.getSlotList(true).expect("slot");
            if slots.is_empty() {
                println!("RUST kart: takılı kart yok");
                break;
            }
            let s = p.openSession(slots[0], PyKCS11::CKF_SERIAL_SESSION).expect("oturum");
            let certs = s.findObjects(&[(PyKCS11::CKA_CLASS, TemplateVal::Ulong(PyKCS11::CKO_CERTIFICATE))]).expect("bul");
            for &c in &certs {
                let _ = s.getAttributeValue(c, &[PyKCS11::CKA_VALUE, PyKCS11::CKA_ID]);
            }
            let hazir = t0.elapsed();
            s.closeSession();
            println!("RUST kart tur {tur}: kullanıcının beklediği {:?} | sonradan kapatma {:?}", hazir, t0.elapsed() - hazir);
        }
        for tur in 1..=2 {
            let t0 = Instant::now();
            let var = card_present();
            println!("RUST card_present (kart iş parçacığı) tur {tur}: {var} {:?}", t0.elapsed());
        }
        drop(p);
        if let Ok(pdf) = std::env::var("OLCUM_PDF") {
            let t = Instant::now();
            let r = udf_converter::convert_to_udf_xml(&pdf);
            println!("RUST pdf→udf: {:?} ({})", t.elapsed(), r.map(|x| format!("{} bayt", x.len())).unwrap_or_else(|e| e));
        }
        if let Ok(udf) = std::env::var("OLCUM_UDF") {
            let b = std::fs::read(&udf).unwrap();
            let t = Instant::now();
            let mut z = ZipArchive::new(Cursor::new(&b[..])).unwrap();
            let mut content = Vec::new();
            z.by_name("content.xml").unwrap().read_to_end(&mut content).unwrap();
            let cms_oncesi = t.elapsed();
            println!("RUST udf aç + content.xml: {:?} ({} bayt)", cms_oncesi, content.len());
        }
    }
}

#[cfg(test)]
mod kart_secim_testleri {
    use super::*;
    use crate::akis_pkcs11::{TokenInfo, CKF_USER_PIN_COUNT_LOW, CKF_USER_PIN_FINAL_TRY, CKF_USER_PIN_LOCKED};

    fn yuva(seriler: &[(&str, bool)]) -> YuvaOzeti {
        YuvaOzeti {
            sertifikalar: seriler
                .iter()
                .map(|(s, ok)| YuvaSertifikasi { seri: Some(s.to_string()), imza_icin: *ok })
                .collect(),
        }
    }

    fn avukat(seri: &str) -> Imzaci {
        Imzaci { seri: Some(seri.into()), ad: Some("Ayşe Yılmaz".into()), ..Default::default() }
    }

    #[test]
    fn seri_ile_dogru_yuva_secilir_sira_ne_olursa() {
        let a = yuva(&[("111", true)]);
        let b = yuva(&[("222", false), ("223", true)]);
        assert_eq!(yuva_sec(&[a.clone(), b.clone()], &avukat("223")), Ok((1, 1)));
        assert_eq!(yuva_sec(&[b.clone(), a.clone()], &avukat("223")), Ok((0, 1)));
        assert_eq!(yuva_sec(&[b, a], &avukat("111")), Ok((1, 0)));
    }

    #[test]
    fn seri_eslesmezse_ilk_yuvaya_dusulmez() {
        let e = yuva_sec(&[yuva(&[("111", true)]), yuva(&[("222", true)])], &avukat("999")).unwrap_err();
        assert!(e.contains("Av. Ayşe Yılmaz'in kartı bulunamadı"), "{e}");
        assert!(e.contains("PIN hiçbir karta gönderilmedi"));
        // Tek kart takılı olsa bile seri tutmuyorsa seçilmez.
        assert!(yuva_sec(&[yuva(&[("111", true)])], &avukat("999")).is_err());
        // Açılamayan (boş) yuva eşleşmez.
        assert!(yuva_sec(&[YuvaOzeti::default()], &avukat("111")).is_err());
    }

    #[test]
    fn seri_bastaki_sifir_ve_bosluk_onemsiz() {
        assert_eq!(yuva_sec(&[yuva(&[("1234", true)])], &avukat(" 001234 ")), Ok((0, 0)));
        assert_eq!(seri_normallestir("00"), Some("0".into()));
        assert_eq!(seri_normallestir("12a"), None);
    }

    #[test]
    fn imza_icin_olmayan_sertifika_secilmez() {
        assert!(yuva_sec(&[yuva(&[("111", false)])], &avukat("111")).is_err());
    }

    #[test]
    fn ayni_seri_iki_kartta_belirsiz() {
        assert!(yuva_sec(&[yuva(&[("5", true)]), yuva(&[("5", true)])], &avukat("5")).is_err());
    }

    #[test]
    fn seri_bilinmiyorsa_yalniz_tek_kartta_eski_davranis() {
        let bos = Imzaci::default();
        assert_eq!(yuva_sec(&[yuva(&[("1", false), ("2", true)])], &bos), Ok((0, 1)));
        assert_eq!(yuva_sec(&[yuva(&[("1", false)])], &bos), Ok((0, 0)));
        let e = yuva_sec(&[yuva(&[("1", true)]), yuva(&[("2", true)])], &bos).unwrap_err();
        assert!(e.contains("2 kart takılı"), "{e}");
        // Açılamayan ikinci yuva da kart sayılır.
        assert!(yuva_sec(&[yuva(&[("1", true)]), YuvaOzeti::default()], &bos).is_err());
        assert!(yuva_sec(&[], &bos).is_err());
        assert!(yuva_sec(&[YuvaOzeti::default()], &bos).is_err());
    }

    #[test]
    fn pin_hakki_azsa_denenmez() {
        let im = avukat("1");
        let t = |f| TokenInfo { label: "AKIS".into(), flags: f, ..Default::default() };
        assert!(pin_denenebilir(&t(0), &im).is_ok());
        assert!(pin_denenebilir(&t(CKF_USER_PIN_LOCKED), &im).unwrap_err().contains("kilitli"));
        assert!(pin_denenebilir(&t(CKF_USER_PIN_FINAL_TRY), &im).unwrap_err().contains("SON PIN"));
        assert!(pin_denenebilir(&t(CKF_USER_PIN_COUNT_LOW), &im).is_err());
    }

    #[test]
    fn pin_red_onekli_hata_taninir() {
        assert!(pin_reddedildi_mi(&format!("E-imza: {PIN_RED_ONEKI}Av. X: PIN yanlış")));
        assert!(!pin_reddedildi_mi("Av. X'in kartı bulunamadı"));
    }

    #[test]
    fn tray_sertifikasi_karttakiyle_eslesir() {
        let k = |yuva, seri: &str, cn: &str, tckn: &str| KartSertifikasi {
            yuva,
            seri: Some(seri.into()),
            cn: Some(cn.into()),
            tckn: Some(tckn.into()),
            imza_icin: true,
            ..Default::default()
        };
        let kartlar = vec![k(0, "10", "AYŞE YILMAZ", "11111111110"), k(1, "20", "MEHMET  KAYA", "22222222220")];
        assert_eq!(seri_eslestir(Some("22222222220"), None, &kartlar), Some("20".into()));
        assert_eq!(seri_eslestir(None, Some("mehmet kaya"), &kartlar), Some("20".into()));
        assert_eq!(seri_eslestir(Some("33333333330"), Some("Ali Veli"), &kartlar), None);
        // Aynı adla iki farklı seri: belirsiz.
        let iki = vec![k(0, "10", "ALİ VELİ", ""), k(1, "11", "ALİ VELİ", "")];
        assert_eq!(seri_eslestir(None, Some("ALİ VELİ"), &iki), None);
    }
}
