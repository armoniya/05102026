//! Yeni açılan icra takibini büroya alma sorusu (12.12.2026, kullanıcı: "İcra takibi açtığımda otomatik olarak
//! dosyayı uyaptan almak isteyip istemediğimi sormasını istiyorum").
//!
//! UYAP esas noyu harç ödendikten sonra verir; ödenmeden önce takip "Tamamlanmayan Dosyalar" listesinde
//! "Ödeme Yapılmadı!" gibi bir yer tutucuyla durur. Programın MTS / XML / ipotek araçları da harcı ödemez: ödeme her
//! durumda UYAP'ın ekranından, vekil sunucudan geçerek yapılır. Bu yüzden takip açılışı vekil sunucuda yakalanır:
//!
//! - Harç ödemesi (`davaAcilisOdemeIslemleri_brd.ajx`) başarılı dönünce "bekleyen ödeme" yazılır. Ödenen dosya,
//!   isteğin `dosyaId`'si en son görülen Tamamlanmayan Dosyalar listesinde aranarak tanınır (UYAP'ın `dosyaId`'si her
//!   yanıtta değişen bir jeton; dosya bu yüzden daire + taraflar metniyle izlenir).
//! - Tamamlanmayan Dosyalar yanıtlarında bekleyen dosyanın numarası gerçek esas noya dönünce dosya "aday" olur.
//!   Ödeme olmadan da, bir önceki listede yer tutuculu görülen dosya gerçek esas noyla görünürse aday olur.
//! - Kullanıcının ekranı listeyi kendisi yenilemezse ödemeden ~8 sn ve ~60 sn sonra liste bir kez istenir (en çok
//!   2 istek; liste o arada görülmüşse istenmez).
//!
//! Sayfa (`buroya_ekle.js`) adayları ofis bilgisayarına sorar (UYAP'a değil) ve "UYAP'tan al" sorusunu gösterir. "UYAP'tan
//! al" mevcut "Büroya ekle" tek dosya işini künye + taraflarla başlatır. Kartın birim numarası liste kaydında yoksa
//! önce büro veritabanındaki daire adlarından, o da yoksa dosya numarasıyla bir UYAP aramasından (1 istek) bulunur.
//! Programın açılışını görmediği eski dosyalar sorulmaz; büroda zaten olan dosya sorulmaz; "Şimdi değil" bir daha
//! sormaz (dosya sonraki "Yeni ve kapanan dosyalar" işinde zaten gelir). Hepsi bellekte; program kapanınca unutulur.

use std::collections::HashMap;
use std::time::Duration;

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};

use crate::esas_no::_ESAS_NO_DESENI;
use crate::ipotek::{_guvenli_liste, _temiz_buyuk};

/// Tamamlanmayan Dosyalar listesi.
pub const LISTE_UCU: &str = "tamamlanmayanDosyalar_brd.ajx";
/// Teşhis izinde en çok bu kadar istek tutulur.
const IZ_SINIR: usize = 40;
/// İcra dosyası tür kodu (UYAP).
const ICRA_TUR_KOD: i64 = 35;
/// Bekleyen ödeme bu kadar saniye sonra unutulur.
const BEKLEYEN_OMRU_SN: f64 = 30.0 * 60.0;
/// Ödemeden sonra listenin istendiği anlar (saniye, ödemeden itibaren).
const KENDI_SORGU_SN: [u64; 2] = [8, 60];
/// En çok bu kadar aday tutulur.
const ADAY_SINIR: usize = 500;

/// Yolun son parçası, küçük harfle (UYAP aynı ucu `_brd` / `_BRD` diye iki biçimde de çağırıyor).
fn uc_adi(path: &str) -> String {
    path.split('?').next().unwrap_or("").trim_end_matches('/').rsplit('/').next().unwrap_or("").to_lowercase()
}

fn yol_sonu(path: &str, son: &str) -> bool {
    uc_adi(path) == son.to_lowercase()
}

/// Harç ödeme ucu mu. Genel haciz takibinde UYAP ekranı `davaAcilisOdemeIslemleri_brd.ajx` kullanıyor (12.12.2026 canlı
/// iz); MTS notuna göre MTS'de `mtsDavaAcilis_BRD.ajx`. "davaacilis" geçen, evrak göndermeyen, iptal etmeyen uçlar sayılır.
pub fn odeme_ucu_mu(path: &str) -> bool {
    let ad = uc_adi(path);
    ad.ends_with(".ajx") && ad.contains("davaacilis") && !ad.contains("evrak") && !ad.contains("iptal")
}

/// Ödeme yanıtının iletisindeki daire ve esas no. 12.12.2026 canlı yanıt:
/// `{"type":"success","message":"Ödeme işlem(ler)i başarıyla gerçekleşti. ... <strong>İzmir 10. İcra Dairesi</strong> -
/// <strong>2026/10552</strong> esas numaralı dosyanız açılmıştır.","log":""}`. Ödenen dosya Tamamlanmayan Dosyalar
/// listesinden çıkıyor, yani esas no yalnız burada görünüyor.
pub fn iletideki_esas(v: &Value) -> Option<(String, String)> {
    static HTML: Lazy<regex::Regex> =
        Lazy::new(|| regex::Regex::new(r"(?i)<strong>\s*([^<]+?)\s*</strong>\s*-\s*<strong>\s*(\d{4}/\d+)\s*</strong>").expect("regex"));
    static DUZ: Lazy<regex::Regex> =
        Lazy::new(|| regex::Regex::new(r"([^.>]*?(?:Dairesi|Müdürlüğü))\s*-\s*(\d{4}/\d+)\s*esas").expect("regex"));
    let ileti = metin(v, &["message", "mesaj"]);
    let c = HTML.captures(&ileti).or_else(|| DUZ.captures(&ileti))?;
    let birim = c[1].trim().to_string();
    let no = c[2].trim().to_string();
    (!birim.is_empty() && esas_mi(&no)).then_some((birim, no))
}

/// Ödeme iletisindeki ödenen tutar ("₺1.407,75 ilgili vezne hesap(lar)ına aktarıldı"). Bulunamazsa `None`.
pub fn iletideki_harc(v: &Value) -> Option<f64> {
    static TUTAR: Lazy<regex::Regex> = Lazy::new(|| regex::Regex::new(r"(?:₺|TL)\s*([0-9][0-9.]*(?:,[0-9]{1,2})?)").expect("regex"));
    let ileti = metin(v, &["message", "mesaj"]);
    let c = TUTAR.captures(&ileti)?;
    c[1].replace('.', "").replace(',', ".").parse::<f64>().ok().filter(|t| *t > 0.0 && *t < 1e10)
}

/// Açılan takibi Günlük İş Raporu için yazar (şema 0050). Aynı daire + esas no ikinci kez yazılmaz.
pub fn takip_acilis_yaz<C: postgres::GenericClient>(c: &mut C, hesap: &str, birim: &str, esas_no: &str, taraflar: &str, harc: Option<f64>) -> Result<bool, String> {
    let kirp = |s: &str, n: usize| -> String { s.trim().chars().take(n).collect() };
    let n = c
        .execute(
            "INSERT INTO takip_acilis (hesap, birim_adi, esas_no, taraflar, harc) VALUES ($1, $2, $3, $4, ($5::float8)::numeric(12,2))
             ON CONFLICT (birim_adi, esas_no) DO NOTHING",
            &[&kirp(hesap, 200), &kirp(birim, 300), &kirp(esas_no, 40), &kirp(taraflar, 2000), &harc],
        )
        .map_err(|e| e.to_string())?;
    Ok(n > 0)
}

/// Teşhis izine yazılacak uç mu (takip açılışı, ödeme, Tamamlanmayan Dosyalar).
fn izlenecek_mi(path: &str) -> bool {
    let ad = uc_adi(path);
    ad.ends_with(".ajx") && ["acilis", "odeme", "harc", "tamamlanmayan", "tevzi"].iter().any(|s| ad.contains(s))
}

fn metin(v: &Value, adlar: &[&str]) -> String {
    for a in adlar {
        match v.get(*a) {
            Some(Value::String(s)) if !s.trim().is_empty() => return s.trim().to_string(),
            Some(Value::Number(n)) => return n.to_string(),
            _ => {}
        }
    }
    String::new()
}

fn simdi() -> f64 {
    crate::icra_guncelle::now_secs()
}

/// UYAP dosya jetonu: tırnaklar ve boşluk dışında karşılaştırılır.
fn jeton(s: &str) -> String {
    s.trim().trim_matches('"').to_string()
}

pub fn esas_mi(dosya_no: &str) -> bool {
    _ESAS_NO_DESENI.is_match(dosya_no.trim())
}

/// Tamamlanmayan Dosyalar kaydı.
#[derive(Debug, Clone, PartialEq)]
pub struct Kayit {
    pub birim_adi: String,
    pub birim_id: String,
    pub dosya_no: String,
    pub dosya_id: String,
    pub taraflar: String,
    pub tur_kod: Option<i64>,
}

impl Kayit {
    fn coz(v: &Value) -> Option<Self> {
        let dosya_no = metin(v, &["dosyaNo"]);
        let taraflar = metin(v, &["taraflar"]);
        if dosya_no.is_empty() && taraflar.is_empty() {
            return None;
        }
        Some(Kayit {
            birim_adi: metin(v, &["birimAdi", "birimAd", "yargiBirimiAdi", "mahkemeAdi", "birim"]).chars().take(255).collect(),
            birim_id: metin(v, &["birimId", "birimID"]).chars().take(32).collect(),
            dosya_no: dosya_no.chars().take(64).collect(),
            dosya_id: metin(v, &["dosyaID", "dosyaId"]).chars().take(255).collect(),
            taraflar: taraflar.chars().take(1000).collect(),
            tur_kod: v.get("dosyaTurKod").and_then(Value::as_i64),
        })
    }

    /// Dosyanın izlendiği anahtar: daire + taraflar (numara ödemeyle değişir, jeton her yanıtta değişir).
    fn izi(&self) -> String {
        format!("{}|{}", _temiz_buyuk(&self.birim_adi), _temiz_buyuk(&self.taraflar))
    }

    /// Adayın anahtarı: daire + esas no.
    pub fn anahtar(&self) -> String {
        format!("{}|{}", _temiz_buyuk(&self.birim_adi), self.dosya_no.trim())
    }
}

/// Tamamlanmayan Dosyalar yanıtının kayıtları.
pub fn kayitlari_coz(body: &[u8]) -> Option<Vec<Kayit>> {
    let v: Value = serde_json::from_slice(body).ok()?;
    Some(_guvenli_liste(&v).iter().filter_map(Kayit::coz).collect())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AdayDurum {
    Bekliyor,
    Alindi,
    Sorulmayacak,
}

#[derive(Debug, Clone)]
pub struct Aday {
    pub kayit: Kayit,
    pub zaman: f64,
    pub durum: AdayDurum,
    /// Sayfa soruyu UYAP'ın ödeme kutusunun içinde gösterdi (ayrı pencere açılmaz).
    pub kutuda: bool,
}

#[derive(Debug, Clone)]
struct Bekleyen {
    /// Ödenen dosyanın izi; ödeme listesiz yapıldıysa (liste hiç görülmediyse) None.
    izi: Option<String>,
    /// Ödeme yanıtında gelen esas no (daire adı olmadan da gelir).
    dosya_no: Option<String>,
    zaman: f64,
}

impl Bekleyen {
    fn uyar(&self, k: &Kayit) -> bool {
        self.izi.as_deref() == Some(k.izi().as_str()) || self.dosya_no.as_deref() == Some(k.dosya_no.trim())
    }
}

#[derive(Default)]
pub struct Durum {
    /// Son görülen liste: iz → kayıt.
    son_liste: HashMap<String, Kayit>,
    liste_goruldu: bool,
    /// Son liste isteğinin tür kodu.
    liste_tur_kod: Option<i64>,
    bekleyen: Vec<Bekleyen>,
    pub adaylar: Vec<Aday>,
}

impl Durum {
    /// Başarılı harç ödemesi. `dosya_id`: ödeme isteğinin jetonu.
    pub fn odeme_gordu(&mut self, dosya_id: &str, dosya_no: Option<String>, zaman: f64) {
        let j = jeton(dosya_id);
        let izi = if j.is_empty() { None } else { self.son_liste.values().find(|k| jeton(&k.dosya_id) == j).map(Kayit::izi) };
        let dosya_no = dosya_no.map(|s| s.trim().to_string()).filter(|s| esas_mi(s));
        self.bekleyen.push(Bekleyen { izi, dosya_no, zaman });
    }

    /// Ödeme iletisinde daire + esas no geldi: aday olur. Taraflar ve birim numarası, ödeme isteğinin jetonuyla son
    /// görülen Tamamlanmayan Dosyalar kaydından alınır. Jeton tevzi dosyasının jetonu, açılan dosyada geçmez: kart,
    /// numarayla UYAP aramasından bulunur (`kart_bul`, dosya_id boş).
    pub fn odeme_iletisi(&mut self, dosya_id: &str, birim: &str, no: &str, zaman: f64) -> bool {
        let j = jeton(dosya_id);
        let liste = if j.is_empty() { None } else { self.son_liste.values().find(|k| jeton(&k.dosya_id) == j).cloned() };
        let liste = liste.filter(|k| k.birim_adi.is_empty() || _temiz_buyuk(&k.birim_adi) == _temiz_buyuk(birim));
        let k = Kayit {
            birim_adi: birim.chars().take(255).collect(),
            birim_id: liste.as_ref().map(|k| k.birim_id.clone()).unwrap_or_default(),
            dosya_no: no.to_string(),
            dosya_id: String::new(),
            taraflar: liste.as_ref().map(|k| k.taraflar.clone()).unwrap_or_default(),
            tur_kod: liste.as_ref().and_then(|k| k.tur_kod),
        };
        if let Some(l) = &liste {
            let izi = l.izi();
            self.bekleyen.retain(|b| b.izi.as_deref() != Some(izi.as_str()));
        }
        self.dogrudan_aday(k, zaman)
    }

    /// Ödeme isteğinin jetonuyla son görülen Tamamlanmayan Dosyalar kaydının tarafları (Günlük İş Raporu, açılan takip).
    pub fn listedeki_taraflar(&self, dosya_id: &str, birim: &str) -> String {
        let j = jeton(dosya_id);
        if j.is_empty() {
            return String::new();
        }
        self.son_liste
            .values()
            .find(|k| {
                jeton(&k.dosya_id) == j
                    && (k.birim_adi.is_empty() || birim.is_empty() || crate::gunluk_rapor::daire_anahtari(&k.birim_adi) == crate::gunluk_rapor::daire_anahtari(birim))
            })
            .map(|k| k.taraflar.clone())
            .unwrap_or_default()
    }

    /// Listede bulunamayan, esas nosu ödeme yanıtından bilinen bekleyenler daire adı olmadan aday olur
    /// (kart UYAP aramasıyla bulunur). Ödemeden sonraki son liste denemesinden sonra çağrılır.
    pub fn numarali_bekleyenleri_ac(&mut self, zaman: f64) -> usize {
        let numaralar: Vec<String> = self.bekleyen.iter().filter_map(|b| b.dosya_no.clone()).collect();
        self.bekleyen.retain(|b| b.dosya_no.is_none());
        numaralar
            .into_iter()
            .filter(|no| {
                let k = Kayit { birim_adi: String::new(), birim_id: String::new(), dosya_no: no.clone(), dosya_id: String::new(), taraflar: String::new(), tur_kod: None };
                !self.adaylar.iter().any(|a| a.kayit.dosya_no == *no) && self.aday_ekle(k, zaman)
            })
            .count()
    }

    pub fn bekleyen_var(&self, zaman: f64) -> bool {
        self.bekleyen.iter().any(|b| zaman - b.zaman < BEKLEYEN_OMRU_SN)
    }

    /// Ödeme yanıtında esas nolu, daireli bir kayıt doğrudan geldiyse.
    pub fn dogrudan_aday(&mut self, k: Kayit, zaman: f64) -> bool {
        if !esas_mi(&k.dosya_no) || k.birim_adi.is_empty() {
            return false;
        }
        self.bekleyen.retain(|b| !b.uyar(&k));
        if let Some(i) = self.bekleyen.iter().position(|b| b.izi.is_none() && b.dosya_no.is_none()) {
            self.bekleyen.remove(i);
        }
        self.aday_ekle(k, zaman)
    }

    /// Tamamlanmayan Dosyalar listesi görüldü; yeni aday sayısı.
    pub fn liste_gordu(&mut self, kayitlar: Vec<Kayit>, tur_kod: Option<i64>, zaman: f64) -> usize {
        self.bekleyen.retain(|b| zaman - b.zaman < BEKLEYEN_OMRU_SN);
        if tur_kod.is_some() {
            self.liste_tur_kod = tur_kod;
        }
        let mut yeni: Vec<Kayit> = Vec::new();
        for k in kayitlar.iter().filter(|k| esas_mi(&k.dosya_no)) {
            let izi = k.izi();
            // Önceki listede yer tutucuyla görülmüştü: harcı şimdi ödendi.
            let gecis = self.son_liste.get(&izi).is_some_and(|o| !esas_mi(&o.dosya_no));
            let bekliyordu = self.bekleyen.iter().any(|b| b.uyar(k));
            if gecis || bekliyordu {
                self.bekleyen.retain(|b| !b.uyar(k));
                yeni.push(k.clone());
            }
        }
        // Ne izi ne numarası bilinen ödeme: önceki listede esas noyla görülmemiş esas nolu kayıtlar. Liste ilk kez
        // görülüyorsa bunlar eski ödenmiş takipler de olabilir; o yüzden yalnız birkaç taneyse sorulur.
        if self.bekleyen.iter().any(|b| b.izi.is_none() && b.dosya_no.is_none()) {
            let adaylar: Vec<Kayit> = kayitlar
                .iter()
                .filter(|k| esas_mi(&k.dosya_no) && !self.son_liste.get(&k.izi()).is_some_and(|o| esas_mi(&o.dosya_no)))
                .filter(|k| !yeni.iter().any(|y| y.izi() == k.izi()))
                .cloned()
                .collect();
            if !adaylar.is_empty() {
                self.bekleyen.retain(|b| b.izi.is_some() || b.dosya_no.is_some());
                if self.liste_goruldu || adaylar.len() <= 3 {
                    yeni.extend(adaylar);
                }
            }
        }
        self.son_liste = kayitlar.into_iter().map(|k| (k.izi(), k)).collect();
        self.liste_goruldu = true;
        yeni.into_iter().filter(|k| self.aday_ekle(k.clone(), zaman)).count()
    }

    fn aday_ekle(&mut self, k: Kayit, zaman: f64) -> bool {
        let a = k.anahtar();
        if self.adaylar.iter().any(|x| x.kayit.anahtar() == a) {
            return false;
        }
        if self.adaylar.len() >= ADAY_SINIR {
            self.adaylar.remove(0);
        }
        self.adaylar.push(Aday { kayit: k, zaman, durum: AdayDurum::Bekliyor, kutuda: false });
        true
    }

    pub fn durum_yaz(&mut self, anahtar: &str, d: AdayDurum) -> bool {
        match self.adaylar.iter_mut().find(|x| x.kayit.anahtar() == anahtar) {
            Some(x) => {
                x.durum = d;
                true
            }
            None => false,
        }
    }
}

static DURUM: Lazy<Mutex<Durum>> = Lazy::new(|| Mutex::new(Durum::default()));

/// İstek gövdesindeki bir alan: JSON, `multipart/form-data` ya da `application/x-www-form-urlencoded`.
pub fn istek_alani(istek_turu: &str, body: &[u8], ad: &str) -> Option<String> {
    let tur = istek_turu.to_ascii_lowercase();
    if tur.contains("multipart/") {
        return crate::portal_talep::alanlar(istek_turu, body).get(ad).cloned();
    }
    if let Ok(v) = serde_json::from_slice::<Value>(body) {
        return Some(metin(&v, &[ad])).filter(|s| !s.is_empty());
    }
    url::form_urlencoded::parse(body).find(|(k, _)| k == ad).map(|(_, v)| v.into_owned())
}

/// Ödeme yanıtı başarılı mı: UYAP açıkça hata demediyse (yanıtın biçimi yalnız tek bir kayıttan biliniyor).
pub fn odeme_basarili(status: u16, yanit: &[u8]) -> bool {
    if status != 200 {
        return false;
    }
    match serde_json::from_slice::<Value>(yanit) {
        Ok(v) => {
            let tur = metin(&v, &["type"]).to_lowercase();
            if !tur.is_empty() {
                return tur == "success";
            }
            v.get("errorCode").is_none() && v.get("error").is_none()
        }
        Err(_) => false,
    }
}

/// Ödeme yanıtındaki esas no (MTS ödemesinde `{"dosyaNo":"2026/899210","dosyaYil":2026,...}`), derinlik sınırlı.
fn yanittaki_esas_no(v: &Value) -> Option<String> {
    fn gez(v: &Value, d: usize) -> Option<String> {
        if d > 4 {
            return None;
        }
        match v {
            Value::Object(o) => {
                let no = metin(v, &["dosyaNo"]);
                if esas_mi(&no) {
                    return Some(no);
                }
                o.values().find_map(|x| gez(x, d + 1))
            }
            Value::Array(a) => a.iter().find_map(|x| gez(x, d + 1)),
            _ => None,
        }
    }
    gez(v, 0)
}

// ── Teşhis izi: takip açılış / ödeme / liste istekleri (yalnız bellekte; GET .../yeni_takip/iz) ──

static IZ: Lazy<Mutex<std::collections::VecDeque<Value>>> = Lazy::new(|| Mutex::new(std::collections::VecDeque::new()));

fn kirp(b: &[u8], n: usize) -> String {
    String::from_utf8_lossy(b).chars().take(n).collect()
}

fn iz_yaz(v: Value) {
    let mut iz = IZ.lock();
    if iz.len() >= IZ_SINIR {
        iz.pop_front();
    }
    iz.push_back(v);
}

/// Ödeme yanıtında esas nolu, daireli kayıtlar (derinlik sınırlı).
fn yanittaki_kayitlar(v: &Value) -> Vec<Kayit> {
    fn gez(v: &Value, d: usize, out: &mut Vec<Kayit>) {
        if d > 5 || out.len() > 20 {
            return;
        }
        match v {
            Value::Array(a) => a.iter().for_each(|x| gez(x, d + 1, out)),
            Value::Object(o) => {
                if let Some(k) = Kayit::coz(v).filter(|k| esas_mi(&k.dosya_no) && !k.birim_adi.is_empty()) {
                    out.push(k);
                }
                o.values().for_each(|x| gez(x, d + 1, out));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    gez(v, 0, &mut out);
    out
}

/// Vekil sunucudan geçen isteği inceler. Yanıtı geciktirmez; UYAP'a kendiliğinden yalnız ödemeden sonra (en çok 2 istek).
/// `hesap`: isteği yapan oturumun Çoklu UYAP hesabı (açılan takip o kişinin Günlük İş Raporu'na yazılır).
pub fn yakala(path: &str, method: &str, status: u16, istek_turu: &str, istek: &[u8], yanit: &[u8], hesap: Option<String>) {
    if method == "POST" && izlenecek_mi(path) {
        let liste = yol_sonu(path, LISTE_UCU);
        iz_yaz(json!({"zaman": simdi(), "uc": uc_adi(path), "status": status, "istek_turu": istek_turu,
                      "istek": kirp(istek, 800), "yanit": kirp(yanit, if liste { 600 } else { 2000 })}));
    }
    if method != "POST" || status != 200 {
        return;
    }
    if yol_sonu(path, LISTE_UCU) {
        if let Some(kayitlar) = kayitlari_coz(yanit) {
            let tur = istek_alani(istek_turu, istek, "dosyaTurKod").and_then(|s| s.trim().parse().ok());
            let n = DURUM.lock().liste_gordu(kayitlar, tur, simdi());
            if n > 0 {
                eprintln!("[yeni_takip] {n} yeni takip büroya alınmayı bekliyor");
            }
        }
        return;
    }
    if !odeme_ucu_mu(path) {
        return;
    }
    let v = serde_json::from_slice::<Value>(yanit).ok();
    let esas_no = v.as_ref().and_then(yanittaki_esas_no);
    if esas_no.is_none() && !odeme_basarili(status, yanit) {
        iz_yaz(json!({"zaman": simdi(), "not": "ödeme ucu görüldü ama başarılı sayılmadı"}));
        return;
    }
    let dosya_id = istek_alani(istek_turu, istek, "dosyaId").unwrap_or_default();
    let zaman = simdi();
    let dogrudan = v.as_ref().map(yanittaki_kayitlar).unwrap_or_default();
    let ileti = v.as_ref().and_then(iletideki_esas);
    iz_yaz(json!({"zaman": zaman, "not": "ödeme görüldü", "esas_no": esas_no, "daireli_kayit": dogrudan.len(), "iletide": ileti}));
    // Günlük İş Raporu: açılan takip (daire + esas no; taraflar ödemeden önceki listeden, harç iletiden). Ek istek yok.
    {
        let (birim, no) = match (&ileti, &esas_no) {
            (Some((b, n)), _) => (b.clone(), n.clone()),
            (None, Some(n)) => (dogrudan.first().map(|k| k.birim_adi.clone()).unwrap_or_default(), n.clone()),
            _ => (String::new(), String::new()),
        };
        if esas_mi(&no) {
            let taraflar = {
                let d = DURUM.lock();
                let t = d.listedeki_taraflar(&dosya_id, &birim);
                if t.is_empty() { dogrudan.first().map(|k| k.taraflar.clone()).unwrap_or_default() } else { t }
            };
            let harc = v.as_ref().and_then(iletideki_harc);
            let hesap = hesap.filter(|h| !h.trim().is_empty()).or_else(crate::kimlik::ofis_hesabi).unwrap_or_default();
            if crate::veritabani::hazir() {
                tokio::spawn(async move {
                    let (b, n) = (birim.clone(), no.clone());
                    match crate::icra_guncelle::vt(move |c| takip_acilis_yaz(c, &hesap, &b, &n, &taraflar, harc)).await {
                        Ok(_) => iz_yaz(json!({"zaman": simdi(), "not": "açılan takip rapora yazıldı", "birim": birim, "esas_no": no})),
                        Err(e) => eprintln!("[yeni_takip] açılan takip yazılamadı: {e}"),
                    }
                });
            }
        }
    }
    {
        let mut d = DURUM.lock();
        let esas_no = esas_no.or_else(|| ileti.as_ref().map(|(_, no)| no.clone()));
        d.odeme_gordu(&dosya_id, esas_no, zaman);
        for k in dogrudan {
            d.dogrudan_aday(k, zaman);
        }
        if let Some((birim, no)) = ileti {
            d.odeme_iletisi(&dosya_id, &birim, &no, zaman);
        }
        if !d.bekleyen_var(zaman) {
            return;
        }
    }
    tokio::spawn(async move {
        for sn in KENDI_SORGU_SN {
            let gecen = (simdi() - zaman).max(0.0) as u64;
            tokio::time::sleep(Duration::from_secs(sn.saturating_sub(gecen))).await;
            if !DURUM.lock().bekleyen_var(simdi()) {
                return;
            }
            if let Err(e) = liste_iste().await {
                iz_yaz(json!({"zaman": simdi(), "not": format!("Tamamlanmayan Dosyalar alınamadı: {e}")}));
            }
        }
        // Listede bulunamadıysa esas no ödeme yanıtından biliniyorsa yine sorulur.
        let n = DURUM.lock().numarali_bekleyenleri_ac(simdi());
        if n > 0 {
            iz_yaz(json!({"zaman": simdi(), "not": format!("{n} takip daire adı olmadan aday oldu")}));
        }
    });
}

/// Arka planda tek UYAP isteği (iş penceresi yok; doğrulama istenirse beklenmez).
async fn uyap_post(uc: &str, govde: Value) -> Result<Vec<u8>, String> {
    let ind = crate::evrak_toplu::Indirme::new(String::new(), "Yeni takip".into(), crate::evrak_toplu::CIKTI_TEK.into(), crate::evrak_toplu::KAPSAM_TUM.into(), None);
    match tokio::time::timeout(Duration::from_secs(60), crate::evrak_toplu::_uyap(&ind, "POST", uc, Some(&govde), None)).await {
        Ok(Ok((200, _, b, _))) => Ok(b),
        Ok(Ok((s, _, _, _))) => Err(format!("UYAP HTTP {s} döndürdü.")),
        Ok(Err(e)) => Err(e),
        Err(_) => {
            ind.iptal_et();
            Err("UYAP yanıt vermedi (ya da güvenlik doğrulaması istedi).".into())
        }
    }
}

async fn liste_iste() -> Result<(), String> {
    let tur = DURUM.lock().liste_tur_kod.unwrap_or(ICRA_TUR_KOD);
    let b = uyap_post(LISTE_UCU, json!({"dosyaTurKod": tur})).await?;
    let kayitlar = kayitlari_coz(&b).ok_or("liste okunamadı")?;
    let toplam = kayitlar.len();
    let n = DURUM.lock().liste_gordu(kayitlar, Some(tur), simdi());
    iz_yaz(json!({"zaman": simdi(), "not": format!("liste kendiliğinden istendi (tür {tur}): {toplam} kayıt, {n} yeni aday"), "ornek": kirp(&b, 600)}));
    if n > 0 {
        eprintln!("[yeni_takip] {n} yeni takip büroya alınmayı bekliyor");
    }
    Ok(())
}

// ── Büro veritabanı ──

fn ayni_daire(a: &str, b: &str) -> bool {
    !a.trim().is_empty() && _temiz_buyuk(a) == _temiz_buyuk(b)
}

/// Dosya büroda var mı (daire adı + yıl/sıra; daire adı bilinmiyorsa numara yeter).
fn buroda_mi<C: postgres::GenericClient>(c: &mut C, k: &Kayit) -> Result<bool, String> {
    let (yil, sira) = crate::icra_veri::yil_sira(&k.dosya_no);
    if yil == 0 {
        return Ok(false);
    }
    let satirlar = c
        .query("SELECT b.ad FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE d.yil = $1 AND d.sira_no = $2", &[&yil, &sira])
        .map_err(|e| format!("veritabanı: {e}"))?;
    Ok(satirlar.iter().any(|s| k.birim_adi.trim().is_empty() || ayni_daire(&s.get::<_, String>(0), &k.birim_adi)))
}

/// Daire adından UYAP birim numarası (büroda o daireden dosya varsa).
fn birim_no<C: postgres::GenericClient>(c: &mut C, birim_adi: &str) -> Result<Option<String>, String> {
    let satirlar = c.query("SELECT birim_id, ad FROM birim", &[]).map_err(|e| format!("veritabanı: {e}"))?;
    Ok(satirlar.iter().find(|s| ayni_daire(&s.get::<_, String>(1), birim_adi)).map(|s| s.get::<_, String>(0)))
}

/// Büroya ekleme kartı (`icra_guncelle::karttan_kunye` alanları).
async fn kart_bul(k: &Kayit, tur_kod: i64) -> Result<Value, String> {
    let kart = |birim_id: &str, birim_adi: &str, dosya_id: &str, tur: i64| {
        json!({"birimId": birim_id, "birimAdi": birim_adi, "dosyaNo": k.dosya_no, "dosyaId": dosya_id, "dosyaTurKod": tur,
               "dosyaTurKodAciklama": "İcra Dosyası", "dosyaDurum": "Açık", "dosyaDurumKod": 0})
    };
    let tur = k.tur_kod.unwrap_or(tur_kod);
    let mut birim_id = k.birim_id.clone();
    if !k.birim_adi.is_empty() && birim_id.is_empty() {
        let ad = k.birim_adi.clone();
        birim_id = crate::icra_guncelle::vt(move |c| birim_no(c, &ad)).await?.unwrap_or_default();
    }
    if !k.birim_adi.is_empty() && !birim_id.is_empty() && !k.dosya_id.is_empty() {
        return Ok(kart(&birim_id, &k.birim_adi, &k.dosya_id, tur));
    }
    // Açılan dosyanın jetonu bilinmiyor (ödeme iletisinden gelen aday) ya da birim bilinmiyor: numarayla UYAP'ta ara (1 istek).
    let (yil, sira) = crate::icra_veri::yil_sira(&k.dosya_no);
    let mut govde = json!({"dosyaDurumKod": 0, "pageSize": 50, "pageNumber": 1, "dosyaYil": yil, "dosyaSira": sira,
                           "birimTuru2": crate::icra_guncelle::BIRIM_TURU2, "birimTuru3": crate::icra_guncelle::BIRIM_TURU3});
    if !birim_id.is_empty() {
        govde["birimId"] = json!(birim_id);
    }
    let b = uyap_post(crate::icra_guncelle::ARAMA, govde).await?;
    let v: Value = serde_json::from_slice(&b).map_err(|_| "UYAP'ın arama yanıtı okunamadı.".to_string())?;
    let uyan: Vec<Value> = crate::gerekceli_karar::kayitlar_listesi(&v)
        .into_iter()
        .filter(|r| metin(r, &["dosyaNo"]) == k.dosya_no.trim())
        .filter(|r| k.birim_adi.is_empty() || ayni_daire(&metin(r, &["birimAdi"]), &k.birim_adi))
        .collect();
    match uyan.as_slice() {
        [r] => Ok(r.clone()),
        [] => Err(format!("{} UYAP'ta henüz bulunamadı; biraz sonra yeniden deneyin.", k.dosya_no)),
        _ => Err(format!("{} numarası birden çok dairede var; dosyayı UYAP'ta açıp kartındaki \"Büroya ekle\" ile ekleyin.", k.dosya_no)),
    }
}

// ── HTTP: /__uyap_agent__/icra_guncelle/yeni_takip[/al|/sorma] ──

type Yanit = (u16, HashMap<String, String>, Vec<u8>);

fn yanit(status: u16, v: Value) -> Yanit {
    let mut h = HashMap::new();
    h.insert("content-type".to_string(), "application/json; charset=utf-8".to_string());
    h.insert("cache-control".to_string(), "no-store".to_string());
    (status, h, serde_json::to_vec(&v).unwrap_or_default())
}

fn aday_sozluk(a: &Aday) -> Value {
    json!({"anahtar": a.kayit.anahtar(), "birim_adi": a.kayit.birim_adi, "dosya_no": a.kayit.dosya_no, "taraflar": a.kayit.taraflar,
           "yas": (simdi() - a.zaman).max(0.0).round(), "kutuda": a.kutuda})
}

pub async fn http(method: &str, eylem: &str, govde: &Value, hesap: Option<&str>) -> Yanit {
    match (eylem, method) {
        // Bekleyen adaylar; büroya o arada girmiş olanlar (başka yoldan eklendi) düşer.
        ("", "GET") => {
            let bekleyen: Vec<Kayit> = DURUM.lock().adaylar.iter().filter(|a| a.durum == AdayDurum::Bekliyor).map(|a| a.kayit.clone()).collect();
            if bekleyen.is_empty() {
                return yanit(200, json!({"adaylar": []}));
            }
            let sorgu = bekleyen.clone();
            let buroda = match crate::icra_guncelle::vt(move |c| sorgu.iter().map(|k| buroda_mi(c, k)).collect::<Result<Vec<bool>, String>>()).await {
                Ok(v) => v,
                Err(e) => return yanit(500, json!({"error": e})),
            };
            let mut d = DURUM.lock();
            for (k, var) in bekleyen.iter().zip(&buroda) {
                if *var {
                    d.durum_yaz(&k.anahtar(), AdayDurum::Alindi);
                }
            }
            let liste: Vec<Value> = d.adaylar.iter().filter(|a| a.durum == AdayDurum::Bekliyor).map(aday_sozluk).collect();
            yanit(200, json!({"adaylar": liste}))
        }
        // Teşhis: son takip açılış / ödeme / liste istekleri ve modülün kararları.
        ("iz", "GET") => {
            let iz: Vec<Value> = IZ.lock().iter().cloned().collect();
            let d = DURUM.lock();
            let bekleyen: Vec<Value> = d.bekleyen.iter().map(|b| json!({"izi": b.izi, "dosya_no": b.dosya_no, "zaman": b.zaman})).collect();
            let adaylar: Vec<Value> = d.adaylar.iter().map(|a| json!({"aday": aday_sozluk(a), "durum": format!("{:?}", a.durum)})).collect();
            yanit(200, json!({"iz": iz, "bekleyen": bekleyen, "adaylar": adaylar, "liste_goruldu": d.liste_goruldu, "liste_kayit": d.son_liste.len()}))
        }
        ("sorma", "POST") => {
            let anahtarlar: Vec<String> = govde.get("anahtarlar").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let mut d = DURUM.lock();
            for a in &anahtarlar {
                d.durum_yaz(a, AdayDurum::Sorulmayacak);
            }
            yanit(200, json!({}))
        }
        // Sayfa soruyu UYAP'ın ödeme kutusunda gösterdi: ayrı pencere bu adaylar için açılmaz.
        ("kutuda", "POST") => {
            let anahtarlar: Vec<String> = govde.get("anahtarlar").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let mut d = DURUM.lock();
            for x in d.adaylar.iter_mut().filter(|x| anahtarlar.contains(&x.kayit.anahtar())) {
                x.kutuda = true;
            }
            yanit(200, json!({}))
        }
        // Tek aday: künye + taraflar ("Büroya ekle" tek dosya işi). Dönen iş sayfada izlenir.
        ("al", "POST") => {
            let anahtar = govde.get("anahtar").and_then(Value::as_str).unwrap_or("").to_string();
            let (k, tur) = {
                let d = DURUM.lock();
                let Some(a) = d.adaylar.iter().find(|a| a.kayit.anahtar() == anahtar) else {
                    return yanit(404, json!({"error": "Bu takip artık listede yok (program yeniden başlamış olabilir)."}));
                };
                (a.kayit.clone(), d.liste_tur_kod.unwrap_or(ICRA_TUR_KOD))
            };
            let kart = match kart_bul(&k, tur).await {
                Ok(v) => v,
                Err(e) => return yanit(409, json!({"error": e})),
            };
            let is_ = json!({"ekle": true, "kart": kart, "taraf": true, "tebligat": false, "ptt": false, "mali": false, "safahat": false, "kesinlesme": false});
            match crate::icra_guncelle::dosya_isi_govdeden(is_, hesap.map(str::to_string)).await {
                Ok(t) => {
                    DURUM.lock().durum_yaz(&anahtar, AdayDurum::Alindi);
                    yanit(201, json!({"tarama": t.sozluk()}))
                }
                Err((kod, e)) => yanit(kod, json!({"error": e})),
            }
        }
        _ => yanit(405, json!({"error": "Yöntem/eylem desteklenmiyor."})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn liste(kayitlar: &[(&str, &str, &str)]) -> Vec<u8> {
        let v: Vec<Value> = kayitlar
            .iter()
            .map(|(id, no, taraf)| json!({"dosyaID": id, "dosyaNo": no, "taraflar": taraf, "birimAdi": "İzmir 3. İcra Dairesi"}))
            .collect();
        serde_json::to_vec(&json!([v, v.len()])).unwrap()
    }

    #[test]
    fn odeme_sonrasi_esas_no() {
        let mut d = Durum::default();
        let l1 = kayitlari_coz(&liste(&[("\"j1\"", "Ödeme Yapılmadı!", "ABC LTD / AYŞE YILMAZ"), ("\"j2\"", "2026/5", "ESKİ DOSYA")])).unwrap();
        assert_eq!(d.liste_gordu(l1, Some(35), 0.0), 0, "ilk listede eski esas nolu dosya aday olmaz");
        d.odeme_gordu("\"j1\"", None, 10.0);
        assert!(d.bekleyen_var(11.0));
        // Jeton yeni yanıtta değişir; dosya daire + taraflarla tanınır.
        let l2 = kayitlari_coz(&liste(&[("\"x9\"", "2026/1234", "ABC LTD / AYŞE YILMAZ"), ("\"x8\"", "2026/5", "ESKİ DOSYA")])).unwrap();
        assert_eq!(d.liste_gordu(l2.clone(), None, 20.0), 1);
        assert_eq!(d.adaylar[0].kayit.dosya_no, "2026/1234");
        assert!(!d.bekleyen_var(21.0), "bekleyen çözüldü");
        assert_eq!(d.liste_gordu(l2, None, 30.0), 0, "aynı aday iki kez eklenmez");
        assert!(d.durum_yaz("İZMİR 3. İCRA DAİRESİ|2026/1234", AdayDurum::Sorulmayacak));
    }

    #[test]
    fn odemesiz_gecis_ve_izsiz_odeme() {
        // Ödeme görülmeden (ör. başka bilgisayardan) yer tutucu → esas no geçişi de aday.
        let mut d = Durum::default();
        d.liste_gordu(kayitlari_coz(&liste(&[("a", "Ödeme Yapılmadı!", "X / Y")])).unwrap(), None, 0.0);
        assert_eq!(d.liste_gordu(kayitlari_coz(&liste(&[("b", "2026/77", "X / Y")])).unwrap(), None, 5.0), 1);
        // Liste hiç görülmeden ödeme: sonraki listede esas nolu bütün kayıtlar aday.
        let mut d = Durum::default();
        d.odeme_gordu("q", None, 0.0);
        assert_eq!(d.liste_gordu(kayitlari_coz(&liste(&[("r", "2026/8", "K / L"), ("s", "Ödeme Yapılmadı!", "M / N")])).unwrap(), None, 9.0), 1);
        assert!(!d.bekleyen_var(10.0));
        // Bekleyen ödeme 30 dk sonra unutulur.
        let mut d = Durum::default();
        d.odeme_gordu("q", None, 0.0);
        assert!(!d.bekleyen_var(BEKLEYEN_OMRU_SN + 1.0));
    }

    #[test]
    fn istek_ve_yanit() {
        assert_eq!(istek_alani("application/json", br#"{"dosyaId":"\"t1\"","odemeTipi":3}"#, "dosyaId").as_deref(), Some("\"t1\""));
        assert_eq!(istek_alani("application/x-www-form-urlencoded", b"dosyaId=%22t1%22&odemeTipi=3", "dosyaId").as_deref(), Some("\"t1\""));
        assert_eq!(istek_alani("application/x-www-form-urlencoded", b"dosyaTurKod=35", "dosyaTurKod").as_deref(), Some("35"));
        assert!(odeme_basarili(200, br#"{"type":"success","message":"ok"}"#));
        assert!(!odeme_basarili(200, br#"{"type":"error","message":"Bakiye yetersiz"}"#));
        assert!(!odeme_basarili(200, br#"{"errorCode":"X"}"#));
        assert!(!odeme_basarili(500, br#"{"type":"success"}"#));
        assert!(!odeme_basarili(200, b"<html>"));
        let y = json!({"type": "success", "dosya": {"dosyaNo": "2026/9", "birimAdi": "Ankara 1. İcra Dairesi", "taraflar": "A / B"}});
        let k = yanittaki_kayitlar(&y);
        assert_eq!(k.len(), 1);
        let mut d = Durum::default();
        d.odeme_gordu("", None, 0.0);
        assert!(d.dogrudan_aday(k[0].clone(), 1.0));
        assert!(!d.bekleyen_var(2.0), "yanıtta esas no geldiyse liste istenmez");
    }

    #[test]
    fn uc_adlari() {
        assert!(odeme_ucu_mu("/mtsDavaAcilis_BRD.ajx"));
        assert!(odeme_ucu_mu("mtsDavaAcilis_brd.ajx?x=1"));
        assert!(odeme_ucu_mu("davaAcilis_brd.ajx"));
        assert!(odeme_ucu_mu("davaAcilisOdemeIslemleri_brd.ajx"));
        assert!(!odeme_ucu_mu("davaAcilisEvrakGonderme_brd.ajx"));
        assert!(!odeme_ucu_mu("dosya_odeme_islemleri_mahkeme_brd.ajx"));
        assert!(!odeme_ucu_mu("davaAcilisIptalEt_brd.ajx"));
        assert!(yol_sonu("/TamamlanmayanDosyalar_BRD.ajx", LISTE_UCU));
    }

    #[test]
    fn canli_odeme_iletisi() {
        // 12.12.2026 canlı iz (taraflar kısaltıldı): ödenen dosya listeden çıkar, esas no iletide gelir.
        let mut d = Durum::default();
        let l = br#"[{"birimID":"1004966","birimAdi":"Izmir 10. Icra Dairesi","dosyaID":"\"KUn1\"","taraflar":"ALACAKLI A / BORCLU B"},
                     {"birimID":"1004966","birimAdi":"Izmir 10. Icra Dairesi","dosyaID":"\"bo0M\"","taraflar":"ALACAKLI A / BORCLU C"}]"#;
        d.liste_gordu(kayitlari_coz(l).unwrap(), Some(35), 0.0);
        let y: Value = serde_json::from_str(r#"{"type":"success","message":"Ödeme işlem(ler)i başarıyla gerçekleşti. ₺1.407,75 ilgili vezne hesap(lar)ına aktarıldı. Yapılan ödemelere ait makbuzlar dosyaya eklendi. <br><br><strong>Izmir 10. Icra Dairesi</strong> - <strong>2026/10552</strong> esas numaralı dosyanız açılmıştır.","log":""}"#).unwrap();
        assert!(odeme_basarili(200, &serde_json::to_vec(&y).unwrap()));
        let (birim, no) = iletideki_esas(&y).unwrap();
        assert_eq!((birim.as_str(), no.as_str()), ("Izmir 10. Icra Dairesi", "2026/10552"));
        // Günlük İş Raporu: ödenen harç ve taraflar (ödemeden önceki listeden, jetonla).
        assert_eq!(iletideki_harc(&y), Some(1407.75));
        assert_eq!(iletideki_harc(&json!({"message": "Ödeme yapıldı."})), None);
        assert_eq!(d.listedeki_taraflar("\"KUn1\"", &birim), "ALACAKLI A / BORCLU B");
        assert_eq!(d.listedeki_taraflar("\"yok\"", &birim), "");
        d.odeme_gordu("\"KUn1\"", Some(no.clone()), 5.0);
        assert!(d.odeme_iletisi("\"KUn1\"", &birim, &no, 5.0));
        assert!(!d.bekleyen_var(6.0), "liste istenmez");
        let a = &d.adaylar[0].kayit;
        assert_eq!((a.birim_id.as_str(), a.taraflar.as_str(), a.dosya_id.as_str()), ("1004966", "ALACAKLI A / BORCLU B", ""));
        // Ödeme sonrası liste (dosya çıktı) yeni aday doğurmaz.
        let l2 = br#"[{"birimID":"1004966","birimAdi":"Izmir 10. Icra Dairesi","dosyaID":"\"x\"","taraflar":"ALACAKLI A / BORCLU C"}]"#;
        assert_eq!(d.liste_gordu(kayitlari_coz(l2).unwrap(), Some(35), 7.0), 0);
        assert_eq!(d.adaylar.len(), 1);
        // HTML'siz ileti de okunur.
        let y2 = json!({"message": "İzmir 3. İcra Dairesi - 2026/77 esas numaralı dosyanız açılmıştır."});
        assert_eq!(iletideki_esas(&y2).map(|x| x.1), Some("2026/77".to_string()));
    }

    #[test]
    fn mts_odeme_yaniti_esas_no() {
        // MTS ödeme yanıtı daire adı taşımaz; esas no listede aranır.
        let y = json!({"dosyaNo": "2026/899210", "dosyaYil": 2026, "dosyaId": "\"yeni\""});
        let no = yanittaki_esas_no(&y);
        assert_eq!(no.as_deref(), Some("2026/899210"));
        assert!(yanittaki_kayitlar(&y).is_empty());
        let mut d = Durum::default();
        d.odeme_gordu("\"eski\"", no.clone(), 0.0);
        // Listede çok eski esas nolu kayıt var; yalnız ödenen numara aday olur.
        let l = kayitlari_coz(&liste(&[("a", "2026/899210", "ABC / AYŞE"), ("b", "2026/1", "X"), ("c", "2026/2", "Y"), ("d", "2026/3", "Z"), ("e", "2026/4", "W")])).unwrap();
        assert_eq!(d.liste_gordu(l, Some(35), 8.0), 1);
        assert_eq!(d.adaylar[0].kayit.birim_adi, "İzmir 3. İcra Dairesi");
        assert!(!d.bekleyen_var(9.0));
        // Listede bulunamazsa daire adı olmadan aday olur.
        let mut d = Durum::default();
        d.odeme_gordu("", no, 0.0);
        assert_eq!(d.liste_gordu(vec![], Some(35), 8.0), 0);
        assert_eq!(d.numarali_bekleyenleri_ac(60.0), 1);
        assert_eq!(d.adaylar[0].kayit.dosya_no, "2026/899210");
        // İzsiz, numarasız ödemede ilk kez görülen kalabalık liste sorulmaz.
        let mut d = Durum::default();
        d.odeme_gordu("", None, 0.0);
        let l = kayitlari_coz(&liste(&[("b", "2026/1", "X"), ("c", "2026/2", "Y"), ("d", "2026/3", "Z"), ("e", "2026/4", "W")])).unwrap();
        assert_eq!(d.liste_gordu(l, Some(35), 8.0), 0);
    }
}
