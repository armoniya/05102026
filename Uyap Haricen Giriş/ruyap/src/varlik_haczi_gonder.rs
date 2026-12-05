//! Sorguda bulunan varlığa haciz talebi (05.12.2026; kullanıcı isteği: "araç, taşınmaz ve SGK hacizlerini de ekle").
//! Dosya penceresi → Ne yapılacak → "<Varlık> haczi gönder…". Tek dosya işinin adımı
//! (`"varlik_haczi": {kalem, bag, secim: [anahtar], onizleme}`). Seçilenler TEK talepte, tek e-imzayla.
//!
//! Akış banka / maaş / alacak haczi ile aynı: `dosya_borclu_list` → `getPortalAvukatTalepList {islemTuru:"haciz"}` →
//! `getIcraTalepEvrakHazirla.uyap` (UDF) → metin denetimi → (önizlemede burada durur) → e-imza →
//! `avukatIcraTalepEvrakiGonder.ajx` (haciz grubu, e-barobirlik kart). Her gönderim `haciz_talebi_gonderim`e yazılır.
//!
//! Kalemler:
//!   * **Araç** (talepKodu 0 "Araç Haczi Talebi", masrafsız; canlıda 28.11.2026 önizlemeyle denendi, not
//!     `borclu-sorgu-kesif`): satır `{...tür, sorguId: 0, plaka: plakaSifreli, plakaYildizli, hacizSerhi: 0,
//!     hacizSerhiText: "Haciz", masraf, fields: [Plaka, Şerh Tipi], id: 0}`. Şifreli plaka oturuma bağlı olabilir: sorgu
//!     bu program açıkken [`TAZE_DK`] dakika içinde yapıldıysa kayıtlı değer, değilse EGM sorgusu yenilenir (1 sorgu hakkı;
//!     hak yoksa gönderilmez, ücretli sorguya girilmez).
//!   * **Taşınmaz** (talepKodu 2; portalın TAKBİS kartı "Haciz Talebine Ekle", main.js 05.12.2026): satır `{...tür, sorguId: 0,
//!     il, ilce, mahalle, ada, parsel, tasinmazId, masraf, bagimsizBolumid, bagimsizBolum: "Kat: …,No: …,Arsa Pay: …,Arsa
//!     Payda: …,Kat Mülkiyeti: …", fields}`. tasinmazId TAKBİS'in sayısal kimliği (oturuma bağlı değil): sorgu yenilenmez.
//!   * **SGK** (talepKodu 6 "SGK Mosip haczi"; SGK Haciz kartı): satır `{...tür, sorguId: 0, kurumAdi: kayıt türü
//!     (kisiTipString), masraf, fields: [Kurum Adı]}`; yalnız UYAP'ın "talep eklenebilir" (show) dediği kayıtlar. Portalın
//!     uyarısı: SGK'daki maaş kaydı için Maaş Haczi Talebi kullanılır; bu talep hastane / eczane gibi hak edişler içindir.
//! MTS dosyasında (tür 294) portal bu düğmeleri göstermez; burada da gönderilmez.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use serde_json::{json, Value};

use crate::borclu_sorgu::{kalan_hak, BAKIYE, EGM};
use crate::icra_guncelle::{dosya_istegi_at, kimlik_bayat_mi, kimlik_yenile, vt, Tarama, Uyap, AG_ONEKI, BORCLU_LISTESI};
use crate::icra_kesinlestirme::{eslesir, html_temizle, kisalt, kisi_kurum_id, neden, udf_mu, BizimBorclu, TALEP_GONDER, TALEP_HAZIRLA, TALEP_LISTESI};
use crate::icra_tebligat as teb;
use crate::maas_haczi_gonder::{gonderim_alanlari, masraf, tutar_metni, Sonuc};

pub const TAZE_DK: u64 = 60;
const EN_COK: usize = 30;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kalem {
    Arac,
    Tasinmaz,
    Sgk,
}

impl Kalem {
    pub fn coz(s: &str) -> Option<Kalem> {
        match s {
            "arac" => Some(Kalem::Arac),
            "tasinmaz" | "tapu" => Some(Kalem::Tasinmaz),
            "sgk" | "sgk_haciz" => Some(Kalem::Sgk),
            _ => None,
        }
    }
    /// `haciz_talebi_gonderim.kalem` ve haciz zincirinin kalemi.
    pub fn kod(self) -> &'static str {
        match self {
            Kalem::Arac => "arac",
            Kalem::Tasinmaz => "tasinmaz",
            Kalem::Sgk => "sgk",
        }
    }
    /// `borclu_sorgu.sorgu_turu`.
    pub fn sorgu_turu(self) -> &'static str {
        match self {
            Kalem::Arac => "arac",
            Kalem::Tasinmaz => "tapu",
            Kalem::Sgk => "sgk_haciz",
        }
    }
    /// UYAP kimliği oturuma bağlı mı (bağlıysa eski sorguda sorgu yenilenir).
    fn oturumlu(self) -> bool {
        matches!(self, Kalem::Arac)
    }
    pub fn ad(self) -> &'static str {
        match self {
            Kalem::Arac => "araç",
            Kalem::Tasinmaz => "taşınmaz",
            Kalem::Sgk => "SGK",
        }
    }
    fn talep_turu(self, l: &[Value]) -> Option<Value> {
        match self {
            Kalem::Arac => l.iter().find(|x| kod(x) == Some(0) && teb::tr_kucuk(&teb::metin(x, "talepAdi")).contains("arac")).cloned(),
            Kalem::Tasinmaz => l.iter().find(|x| kod(x) == Some(2)).cloned(),
            Kalem::Sgk => l.iter().find(|x| kod(x) == Some(6)).cloned(),
        }
    }
}

/// Bu dosyada programdan gönderilen alacak / araç / taşınmaz / SGK haciz talepleri, yeniden eskiye:
/// (kalem, borçlu bağı, konu anahtarları, gün YYYY-AA-GG, sonuç). Sorgu sonuçlarında kalem başına gösterilir.
pub fn program_gonderimleri<C: postgres::GenericClient>(c: &mut C, dosya: i64) -> Result<Vec<(String, i64, Vec<String>, String, String)>, String> {
    Ok(c
        .query(
            "SELECT kalem, coalesce(dosyataraf_id, 0), konu_anahtari, to_char(zaman AT TIME ZONE 'Europe/Istanbul', 'YYYY-MM-DD'), sonuc
               FROM haciz_talebi_gonderim WHERE dosya_id = $1 AND kalem IN ('alacak', 'arac', 'tasinmaz', 'sgk') ORDER BY zaman DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get::<_, String>(2).split(',').filter(|s| !s.is_empty()).map(str::to_string).collect(), r.get(3), r.get(4)))
        .collect())
}

/// talepKodu sayı ya da metin gelebilir (portal `"2"==e.talepKodu` ile karşılaştırır).
fn kod(x: &Value) -> Option<i64> {
    x["talepKodu"].as_i64().or_else(|| teb::metin(x, "talepKodu").trim().parse().ok())
}

// ── Bu program açıkken yapılan sorgular ─────────────────────────────────────────────────────────

fn taze_depo() -> &'static Mutex<HashMap<(i64, i64, &'static str), Instant>> {
    static D: OnceLock<Mutex<HashMap<(i64, i64, &'static str), Instant>>> = OnceLock::new();
    D.get_or_init(|| Mutex::new(HashMap::new()))
}

/// `borclu_sorgu` sonuçlu sorguyu kaydedince çağırır.
pub(crate) fn sorgu_yapildi(dosya: i64, bag: i64, tur: &str) {
    if let Some(k) = Kalem::coz(tur) {
        taze_depo().lock().unwrap().insert((dosya, bag, k.sorgu_turu()), Instant::now());
    }
}

fn taze_mi(dosya: i64, bag: i64, k: Kalem) -> bool {
    taze_depo().lock().unwrap().get(&(dosya, bag, k.sorgu_turu())).is_some_and(|z| z.elapsed().as_secs() < TAZE_DK * 60)
}

// ── İstek ve hedefler ───────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct VarlikIstegi {
    pub kalem: Kalem,
    pub bag: i64,
    pub secim: Vec<String>,
    pub onizleme: bool,
}

pub fn istek_coz(v: &Value) -> Result<Option<VarlikIstegi>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let kalem = Kalem::coz(&teb::metin(v, "kalem")).ok_or("Varlık haczi: kalem geçersiz.")?;
    let bag = v["bag"].as_i64().filter(|b| *b > 0).ok_or("Varlık haczi: borçlu seçilmedi.")?;
    let mut secim: Vec<String> = Vec::new();
    for s in v["secim"].as_array().ok_or("Varlık haczi: seçim gelmedi.")? {
        let s = s.as_str().unwrap_or("").trim().to_string();
        if s.is_empty() || s.chars().count() > 200 {
            return Err("Varlık haczi: seçim geçersiz.".into());
        }
        if !secim.contains(&s) {
            secim.push(s);
        }
    }
    if secim.is_empty() || secim.len() > EN_COK {
        return Err(format!("Varlık haczi: 1 ile {EN_COK} arasında seçim yapın."));
    }
    Ok(Some(VarlikIstegi { kalem, bag, secim, onizleme: v["onizleme"].as_bool().unwrap_or(false) }))
}

/// Talebin hedefi: sorgu sonucundaki varlık.
#[derive(Debug, Clone, PartialEq)]
pub struct Hedef {
    /// Seçim anahtarı ([`arac_anahtari`]).
    pub anahtar: String,
    /// Kullanıcıya gösterilen ad (açık plaka varsa o).
    pub ad: String,
    /// UYAP'ın talepte istediği kimlik (araçta şifreli plaka).
    pub kimlik: String,
    /// Araçta maskeli plaka.
    pub maskeli: String,
    /// Araçta açık plaka (biliniyorsa; metin denetimi).
    pub acik: String,
    /// Kaleme özgü alanlar (taşınmaz: il, ilce, mahalle, ada, parsel, bagimsiz_bolum).
    pub ek: Value,
}

/// Seçim anahtarı için metin: Türkçe harf sadeleşir, boşluk atılır (tarayıcıdaki `dpVarlikAnahtar` ile aynı).
pub fn anahtar_metni(s: &str) -> String {
    teb::tr_kucuk(s).chars().filter(|c| !c.is_whitespace()).collect()
}

/// Bağımsız bölüm metni (portalın biçimi).
pub fn bagimsiz_bolum_metni(bb: &Value) -> String {
    let m = |a: &str| teb::metin(bb, a);
    format!("Kat: {},No: {},Arsa Pay: {},Arsa Payda: {},Kat Mülkiyeti: {}", m("kat"), m("no"), m("arsaPay"), m("arsaPayda"), m("bagimsizBolumTip"))
}

/// Araç anahtarı: maskeli plaka + marka + model yılı (şifreli plaka oturuma bağlı; maskeli değişmez).
pub fn arac_anahtari(maskeli: &str, marka: &str, model: &str) -> String {
    format!("{}|{}|{}", anahtar_metni(maskeli), anahtar_metni(marka), anahtar_metni(model))
}

fn egm_hedefi(r: &Value) -> Hedef {
    let m = |a: &str| teb::metin(r, a).trim().to_string();
    Hedef { anahtar: arac_anahtari(&m("plaka"), &m("marka"), &m("model")), ad: m("plaka"), kimlik: m("plakaSifreli"), maskeli: m("plaka"), acik: String::new(), ek: Value::Null }
}

/// Portalın talep satırı.
pub fn talep_satiri(k: Kalem, tur: &Value, h: &Hedef) -> Value {
    let mut r = tur.clone();
    match k {
        Kalem::Arac => {
            r["sorguId"] = json!(0);
            r["plaka"] = json!(h.kimlik);
            r["plakaYildizli"] = json!(h.maskeli);
            r["hacizSerhi"] = json!(0);
            r["hacizSerhiText"] = json!("Haciz");
            r["masraf"] = json!(masraf(tur));
            r["fields"] = json!([{"id": "plakaYildizli", "title": "Plaka"}, {"id": "hacizSerhiText", "title": "Şerh Tipi"}]);
            r["id"] = json!(0);
        }
        Kalem::Tasinmaz => {
            let e = &h.ek;
            r["sorguId"] = json!(0);
            for a in ["il", "ilce", "mahalle", "ada", "parsel"] {
                r[a] = json!(teb::metin(e, a));
            }
            r["tasinmazId"] = h.kimlik.parse::<i64>().map(|n| json!(n)).unwrap_or_else(|_| json!(h.kimlik));
            r["masraf"] = json!(masraf(tur));
            r["bagimsizBolumid"] = json!("");
            let mut f = vec![json!({"id": "il", "title": "İl"}), json!({"id": "ilce", "title": "İlçe"}), json!({"id": "mahalle", "title": "Mahalle"}),
                             json!({"id": "ada", "title": "Ada"}), json!({"id": "parsel", "title": "Parsel"})];
            let bb = &e["bagimsiz_bolum"];
            if bb.is_object() {
                r["bagimsizBolumid"] = bb.get("bagimsizBolumid").cloned().unwrap_or(json!(""));
                r["bagimsizBolum"] = json!(bagimsiz_bolum_metni(bb));
                f.push(json!({"id": "bagimsizBolum", "title": "Bağımsız Bölüm"}));
            }
            r["fields"] = Value::Array(f);
        }
        Kalem::Sgk => {
            r["sorguId"] = json!(0);
            r["kurumAdi"] = json!(h.kimlik);
            r["masraf"] = json!(masraf(tur));
            r["fields"] = json!([{"id": "kurumAdi", "title": "Kurum Adı"}]);
        }
    }
    r
}

/// Hazırlanan evrak bu talep mi: "haciz" geçer ve (araçta) açık plakası bilinen her araç metinde var.
pub fn metin_uygun(k: Kalem, metin: &str, hedefler: &[Hedef]) -> bool {
    let m = teb::tr_kucuk(metin);
    let duz: String = m.chars().filter(|c| !c.is_whitespace()).collect();
    let haciz = m.contains("haciz") || m.contains("haczi");
    match k {
        Kalem::Arac => {
            haciz && m.contains("arac")
                && hedefler.iter().filter(|h| !h.acik.is_empty()).all(|h| duz.contains(&teb::tr_kucuk(&h.acik).chars().filter(|c| !c.is_whitespace()).collect::<String>()))
        }
        // Her taşınmazın ada ve parsel numarası metinde geçer.
        Kalem::Tasinmaz => haciz && hedefler.iter().all(|h| ["ada", "parsel"].iter().all(|a| duz.contains(&anahtar_metni(&teb::metin(&h.ek, a))))),
        // Her kaydın adındaki ilk anlamlı sözcük metinde geçer (UYAP kayıt türünü metne yazar).
        Kalem::Sgk => haciz && hedefler.iter().all(|h| teb::tr_kucuk(&h.kimlik).split(|c: char| !c.is_alphanumeric()).find(|w| w.chars().count() >= 3).is_none_or(|w| m.contains(w))),
    }
}

struct Bilgi {
    borclu: BizimBorclu,
    dosya_no: String,
    hedefler: Vec<Hedef>,
    eksik: Vec<String>,
}

fn bilgiler_oku<C: postgres::GenericClient>(c: &mut C, dosya: i64, ist: &VarlikIstegi) -> Result<Bilgi, String> {
    let borclu = crate::icra_kesinlestirme::dosya_borclulari(c, dosya)?.into_iter().find(|b| b.bag == ist.bag).ok_or("Borçlu bu dosyada bulunamadı.")?;
    let s = c.query_one("SELECT dosya_no, tur_kod FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?;
    let (dosya_no, tur_kod): (String, i32) = (s.get(0), s.get(1));
    if tur_kod == 294 {
        return Err(format!("MTS dosyasında {} haczi talebi gönderilemez (UYAP göstermiyor).", ist.kalem.ad()));
    }
    let son: Option<i64> = c
        .query_opt(
            "SELECT id FROM borclu_sorgu WHERE dosya_id = $1 AND borclu_id = $2 AND sorgu_turu = $3 AND durum = 'var'
              ORDER BY sorgulama_zamani DESC NULLS LAST, id DESC LIMIT 1",
            &[&dosya, &ist.bag, &ist.kalem.sorgu_turu()],
        )
        .map_err(hata)?
        .map(|r| r.get(0));
    let Some(son) = son else { return Err(format!("Bu borçlunun sonuçlu {} sorgusu yok.", ist.kalem.ad())) };
    let kayitli: Vec<Hedef> = match ist.kalem {
        Kalem::Arac => c
            .query("SELECT plaka, plaka_maskeli, plaka_sifreli, marka, model_yili FROM sorgu_arac WHERE sorgu_id = $1 ORDER BY sira", &[&son])
            .map_err(hata)?
            .iter()
            .map(|r| {
                let (acik, maskeli, sifreli, marka): (String, String, String, String) = (r.get(0), r.get(1), r.get(2), r.get(3));
                let model: String = r.get(4);
                Hedef { anahtar: arac_anahtari(&maskeli, &marka, &model), ad: if acik.is_empty() { maskeli.clone() } else { acik.clone() }, kimlik: sifreli, maskeli, acik, ek: Value::Null }
            })
            .collect(),
        Kalem::Tasinmaz => c
            .query("SELECT tasinmaz_id, il, ilce, mahalle, ada, parsel, bagimsiz_bolum, nitelik FROM sorgu_tasinmaz WHERE sorgu_id = $1 ORDER BY sira", &[&son])
            .map_err(hata)?
            .iter()
            .filter_map(|r| {
                let id: i64 = r.get::<_, Option<i64>>(0)?;
                let (il, ilce, mah, ada, parsel): (String, String, String, String, String) = (r.get(1), r.get(2), r.get(3), r.get(4), r.get(5));
                let bb: Option<Value> = r.get(6);
                let nitelik: String = r.get(7);
                let ad = format!("{il}/{ilce} {mah} {ada} ada {parsel} parsel{}", if nitelik.is_empty() { String::new() } else { format!(" ({nitelik})") });
                Some(Hedef { anahtar: id.to_string(), ad, kimlik: id.to_string(), maskeli: String::new(), acik: String::new(),
                             ek: json!({"il": il, "ilce": ilce, "mahalle": mah, "ada": ada, "parsel": parsel, "bagimsiz_bolum": bb.filter(|x| x.is_object())}) })
            })
            .collect(),
        Kalem::Sgk => c
            .query("SELECT kayit_turu FROM sorgu_sgk_haciz WHERE sorgu_id = $1 AND talep_eklenebilir ORDER BY sira", &[&son])
            .map_err(hata)?
            .iter()
            .map(|r| {
                let tur: String = r.get(0);
                Hedef { anahtar: anahtar_metni(&tur), ad: tur.clone(), kimlik: tur, maskeli: String::new(), acik: String::new(), ek: Value::Null }
            })
            .collect(),
    };
    let mut hedefler = Vec::new();
    let mut eksik = Vec::new();
    for s in &ist.secim {
        match kayitli.iter().find(|h| &h.anahtar == s) {
            Some(h) => hedefler.push(h.clone()),
            None => eksik.push(s.clone()),
        }
    }
    Ok(Bilgi { borclu, dosya_no, hedefler, eksik })
}

// ── UYAP adımları ────────────────────────────────────────────────────────────────────────────────

/// Döner: Ok(taze hedefler, not) ya da Err(neden; gönderilmez).
async fn yeniden_sorgula<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, kisi: i64, k: Kalem, secim: &[Hedef], ad: &str) -> Result<Result<(Vec<Hedef>, String), String>, String> {
    let once = kalan_hak(&dosya_istegi_at(t, u, BAKIYE, dosya, uyap_id, json!({})).await?);
    if once.unwrap_or(0) < 1 {
        return Ok(Err(format!("kayıtlı {} kimlikleri eskidi ve sorguyu yenilemek için ücretsiz sorgu hakkı yok (ücretli sorguya girilmedi)", k.ad())));
    }
    t.mesaj_yaz(format!("{ad}: {} sorgusu yenileniyor (UYAP kimlikleri için)…", k.ad()));
    let bulunan: Vec<Hedef> = match k {
        Kalem::Arac => {
            let y = dosya_istegi_at(t, u, EGM, dosya, uyap_id, json!({"kisiKurumId": kisi, "pageIndex": 0})).await?;
            y.as_ref().map(|v| crate::sorgu_varlik::araclar(v).0).unwrap_or_default().iter().map(egm_hedefi).collect()
        }
        Kalem::Tasinmaz | Kalem::Sgk => return Ok(Err(format!("{} kimliği eksik", k.ad()))),
    };
    let sonra = kalan_hak(&dosya_istegi_at(t, u, BAKIYE, dosya, uyap_id, json!({})).await?);
    let not = match (once, sonra) {
        (Some(o), Some(s)) => format!("{} sorgusu yenilendi (kalan hak {o}→{s}; yeni sonuç kaydedilmedi)", k.ad()),
        _ => format!("{} sorgusu yenilendi", k.ad()),
    };
    let mut out = Vec::new();
    for h in secim {
        match bulunan.iter().find(|b| b.anahtar == h.anahtar) {
            Some(b) => out.push(Hedef { kimlik: b.kimlik.clone(), ..h.clone() }),
            None => return Ok(Err(format!("{not}; {} artık sonuçta yok", h.ad))),
        }
    }
    Ok(Ok((out, not)))
}

#[derive(Debug, Clone)]
pub struct Cikti {
    pub sonuc: Sonuc,
    pub hedefler: Vec<Hedef>,
    pub tutar: Option<f64>,
    pub ozet: String,
    pub not: String,
}

/// Dış hata: ağ (okumada), iptal, e-imza.
#[allow(clippy::too_many_arguments)]
async fn gonder<U: Uyap>(
    t: &Tarama,
    u: &U,
    dosya: i64,
    uyap_id: &mut String,
    dosya_no: &str,
    k: Kalem,
    borclu: &BizimBorclu,
    hedefler: Vec<Hedef>,
    taze: bool,
    onizleme: bool,
) -> Result<Cikti, String> {
    use Sonuc::*;
    let mut not = String::new();
    macro_rules! don {
        ($s:expr, $h:expr, $t:expr, $o:expr) => {
            return Ok(Cikti { sonuc: $s, hedefler: $h, tutar: $t, ozet: $o, not })
        };
    }
    t.mesaj_yaz(format!("{}: borçlu listesi alınıyor…", borclu.ad));
    let liste = match dosya_istegi_at(t, u, BORCLU_LISTESI, dosya, uyap_id, json!({})).await? {
        Some(Value::Array(a)) => a,
        v => don!(Red(format!("UYAP borçlu listesi alınamadı ({})", neden(&v))), hedefler, None, String::new()),
    };
    let adaylar: Vec<&Value> = liste.iter().filter(|r| r.is_object() && eslesir(borclu, r)).collect();
    let kkid = match adaylar.as_slice() {
        [r] => match kisi_kurum_id(r) {
            Some(x) => x,
            None => don!(Engel("UYAP borçlu kaydında kişi / kurum kimliği yok".into()), hedefler, None, String::new()),
        },
        [] => don!(Engel("borçlu UYAP'ın borçlu listesinde eşleşmedi".into()), hedefler, None, String::new()),
        _ => don!(Engel("UYAP'ın borçlu listesinde bu borçluya birden çok kayıt uyuyor".into()), hedefler, None, String::new()),
    };
    let v = dosya_istegi_at(t, u, TALEP_LISTESI, dosya, uyap_id, json!({"islemTuru": "haciz"})).await?;
    let tur = match &v {
        Some(Value::Array(a)) => k.talep_turu(a),
        _ => don!(Red(format!("UYAP haciz talep türleri alınamadı ({})", neden(&v))), hedefler, None, String::new()),
    };
    let Some(tur) = tur else {
        don!(Engel(format!("UYAP'ın haciz talep listesinde {} haczi talebi yok (dosya durumu izin vermiyor)", k.ad())), hedefler, None, String::new());
    };
    let hedefler = if (!k.oturumlu() || taze) && hedefler.iter().all(|h| !h.kimlik.is_empty()) {
        hedefler
    } else {
        match yeniden_sorgula(t, u, dosya, uyap_id, kkid, k, &hedefler, &borclu.ad).await? {
            Ok((h, m)) => {
                not = m;
                h
            }
            Err(e) => don!(Engel(e), hedefler, None, String::new()),
        }
    };
    if let Some(h) = hedefler.iter().find(|h| h.kimlik.is_empty()) {
        don!(Engel(format!("{}: UYAP kimliği yok", h.ad)), hedefler, None, String::new());
    }
    let tutar = ((hedefler.len() as f64) * masraf(&tur) * 100.0).round() / 100.0;
    let bilgiler = Value::Array(hedefler.iter().map(|h| talep_satiri(k, &tur, h)).collect()).to_string();
    t.mesaj_yaz(format!("{}: {} haczi talep evrakı hazırlanıyor…", borclu.ad, k.ad()));
    let govde = |id: &str| json!({"dosyaId": id, "filename": dosya_no, "kisiKurumId": kkid, "talepBilgileri": bilgiler});
    let (mut st, mut udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
    if !udf_mu(st, &udf) && kimlik_bayat_mi(&String::from_utf8_lossy(&udf)) {
        if let Some(yeni) = kimlik_yenile(t, u, dosya, uyap_id).await? {
            *uyap_id = yeni;
            (st, udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
        }
    }
    if !udf_mu(st, &udf) {
        don!(Red(format!("UYAP talep evrakını hazırlamadı (HTTP {st}): {}", kisalt(&udf))), hedefler, Some(tutar), String::new());
    }
    let metin = crate::udf_oku::oku(&udf).map(|x| x.metin).unwrap_or_else(|| String::from_utf8_lossy(&udf).into_owned());
    let ozet: String = metin.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(900).collect();
    if !metin_uygun(k, &metin, &hedefler) {
        don!(Red(format!("UYAP'ın hazırladığı evrakta seçilen {} için haciz metni görünmüyor; gönderilmedi", k.ad())), hedefler, Some(tutar), ozet);
    }
    if onizleme {
        don!(Engel("önizleme: talep hazırlandı, gönderilmedi".into()), hedefler, Some(tutar), ozet);
    }
    let ad = format!("{}_{}_Haczi_Talebi", dosya_no.replace(['/', '\\'], "_"), k.kod());
    t.mesaj_yaz(format!("{}: talep e-imzayla imzalanıyor…", borclu.ad));
    let imzali = u.imzala(udf, format!("{ad}.udf")).await.map_err(|e| format!("{e}. {} haczi talebi gönderilmedi.", k.ad()))?;
    t.mesaj_yaz(format!("{}: {} haczi talebi gönderiliyor ({} kalem, {} TL)…", borclu.ad, k.ad(), hedefler.len(), tutar_metni(tutar)));
    let imzali_ad = format!("{ad}_imzali.udf");
    let s = match u.yukle(TALEP_GONDER, gonderim_alanlari(uyap_id, kkid, tutar, &bilgiler, &imzali_ad, imzali)).await {
        Ok(Some(v)) if teb::metin(&v, "type") == "success" => Gonderildi(html_temizle(&teb::metin(&v, "message"))),
        Ok(v) => {
            let m = v.as_ref().map(|v| html_temizle(&teb::metin(v, "message"))).filter(|m| !m.is_empty()).unwrap_or_else(|| neden(&v));
            Red(format!("UYAP gönderimi kabul etmedi: {m}"))
        }
        Err(e) if e.starts_with(AG_ONEKI) => Belirsiz(e.trim_start_matches(AG_ONEKI).to_string()),
        Err(e) => return Err(e),
    };
    Ok(Cikti { sonuc: s, hedefler, tutar: Some(tutar), ozet, not })
}

/// Tek dosya işinin adımı. Gönderim sonucu `haciz_talebi_gonderim`e yazılır (önizleme yazılmaz). Sonuç `maas_sonuc`ta.
pub(crate) async fn adim<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str, ist: &VarlikIstegi) -> Result<(), String> {
    let i2 = ist.clone();
    let b = vt(move |c| bilgiler_oku(c, dosya, &i2)).await;
    t.asama(ist.kalem.kod(), 1);
    let bos = |m: String| Cikti { sonuc: Sonuc::Engel(m), hedefler: Vec::new(), tutar: None, ozet: String::new(), not: String::new() };
    let k = ist.kalem;
    let sonuc = match b {
        Err(e) => Ok(bos(e)),
        Ok(b) if !b.eksik.is_empty() => Ok(bos(format!("son {} sorgusunda bulunamayan seçim var; sorgu sonuçlarını yenileyip yeniden seçin", k.ad()))),
        Ok(b) => gonder(t, u, dosya, uyap_id, &b.dosya_no, k, &b.borclu, b.hedefler, taze_mi(dosya, ist.bag, k), ist.onizleme).await,
    };
    let Cikti { sonuc: s, hedefler, tutar, ozet, not } = match &sonuc {
        Ok(x) => x.clone(),
        Err(e) => bos(e.clone()),
    };
    let (kod, mesaj) = match &s {
        Sonuc::Gonderildi(m) => ("gonderildi", m.clone()),
        Sonuc::Red(m) => ("red", m.clone()),
        Sonuc::Engel(m) => ("engel", m.clone()),
        Sonuc::Belirsiz(m) => ("belirsiz", m.clone()),
    };
    if !not.is_empty() {
        t.inner.lock().unwrap().rapor.push(format!("{etiket}: {not}."));
    }
    let adlar: Vec<String> = hedefler.iter().map(|h| h.ad.clone()).collect();
    if !ist.onizleme && !hedefler.is_empty() {
        let yazan = crate::kimlik::ofis_hesabi().unwrap_or_default();
        let konu: String = adlar.join(", ").chars().take(400).collect();
        let anahtar: String = hedefler.iter().map(|h| h.anahtar.clone()).collect::<Vec<_>>().join(",").chars().take(400).collect();
        let (bag, m2, kalem) = (ist.bag, mesaj.clone(), k.kod());
        vt(move |c| {
            c.execute(
                "INSERT INTO haciz_talebi_gonderim (dosya_id, dosyataraf_id, kalem, konu, konu_anahtari, sonuc, mesaj, tutar, yazan)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, ($8::float8)::numeric(12,2), $9)",
                &[&dosya, &bag, &kalem, &konu, &anahtar, &kod, &m2, &tutar, &yazan],
            )
            .map(|_| ())
            .map_err(hata)
        })
        .await?;
    }
    let liste = if adlar.is_empty() { String::new() } else { format!(" ({})", adlar.join(", ")) };
    let tl = tutar.filter(|x| *x > 0.0).map(|x| format!(", {} TL", tutar_metni(x))).unwrap_or_default();
    let satir = match &s {
        _ if ist.onizleme && matches!(s, Sonuc::Engel(_)) && !ozet.is_empty() => {
            format!("✔ {etiket}: {} haczi talebi hazırlandı, GÖNDERİLMEDİ (önizleme){liste}{tl}. Evrak metni: {ozet}", k.ad())
        }
        Sonuc::Gonderildi(m) => format!("✔ {etiket}: {} haczi talebi gönderildi{liste}{tl}.{}", k.ad(), if m.is_empty() { String::new() } else { format!(" UYAP: {m}") }),
        Sonuc::Red(m) => format!("✘ {etiket}: {} haczi talebi gönderilemedi — {m}.", k.ad()),
        Sonuc::Engel(m) => format!("✘ {etiket}: {} haczi talebi gönderilmedi — {m}.", k.ad()),
        Sonuc::Belirsiz(m) => format!("? {etiket}: gönderim sırasında bağlantı koptu ({m}); talebin UYAP'a ulaşıp ulaşmadığı bilinmiyor — evrak listesinden kontrol edin."),
    };
    {
        let mut g = t.inner.lock().unwrap();
        g.rapor.push(satir.clone());
        g.maas_sonuc = satir.trim_start_matches(['✔', '✘', '?', ' ']).chars().take(400).collect();
    }
    sonuc.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tur() -> Value {
        json!({"grupKodu": 0, "talepKodu": 0, "talepAdi": "Araç Haczi Talebi", "talepMasrafi": 0, "className": "X"})
    }
    fn hedef() -> Hedef {
        Hedef { anahtar: arac_anahtari("35KE***1", "FORD", "2015"), ad: "35KE8431".into(), kimlik: "SIFRE1".into(), maskeli: "35KE***1".into(), acik: "35KE8431".into(), ek: Value::Null }
    }

    #[test]
    fn arac_satiri_ve_metin() {
        let r = talep_satiri(Kalem::Arac, &tur(), &hedef());
        assert_eq!((r["talepKodu"].clone(), r["plaka"].clone(), r["plakaYildizli"].clone(), r["hacizSerhi"].clone(), r["sorguId"].clone()),
                   (json!(0), json!("SIFRE1"), json!("35KE***1"), json!(0), json!(0)));
        assert!(metin_uygun(Kalem::Arac, "1-35KE8431 plakalı araca HACİZ konulmasını talep ederim.", &[hedef()]));
        assert!(!metin_uygun(Kalem::Arac, "1-35KE9999 plakalı araca HACİZ konulmasını talep ederim.", &[hedef()]));
        assert_eq!(arac_anahtari("35 KE ***1", "Ford", "2015"), arac_anahtari("35KE***1", "FORD", "2015"));
        let i = istek_coz(&json!({"kalem": "arac", "bag": 3, "secim": ["a", "a", "b"], "onizleme": true})).unwrap().unwrap();
        assert_eq!((i.kalem, i.secim.len(), i.onizleme), (Kalem::Arac, 2, true));
        assert!(istek_coz(&json!({"kalem": "uzay", "bag": 3, "secim": ["a"]})).is_err());
        assert!(istek_coz(&json!({"kalem": "arac", "bag": 3, "secim": []})).is_err());
    }

    #[test]
    fn tasinmaz_ve_sgk_satiri() {
        let tur = json!({"grupKodu": 0, "talepKodu": "2", "talepAdi": "Taşınmaz Haczi Talebi", "talepMasrafi": 25});
        let h = Hedef { anahtar: "998877".into(), ad: "x".into(), kimlik: "998877".into(), maskeli: String::new(), acik: String::new(),
                        ek: json!({"il": "İZMİR", "ilce": "ÇEŞME", "mahalle": "ALAÇATI", "ada": "123", "parsel": "45",
                                   "bagimsiz_bolum": {"kat": "2", "no": "5", "arsaPay": "1", "arsaPayda": "20", "bagimsizBolumTip": "KAT MÜLKİYETİ", "bagimsizBolumid": 77}}) };
        let r = talep_satiri(Kalem::Tasinmaz, &tur, &h);
        assert_eq!((r["tasinmazId"].clone(), r["ada"].clone(), r["parsel"].clone(), r["bagimsizBolumid"].clone(), r["masraf"].clone()), (json!(998877), json!("123"), json!("45"), json!(77), json!(25.0)));
        assert_eq!(r["bagimsizBolum"], json!("Kat: 2,No: 5,Arsa Pay: 1,Arsa Payda: 20,Kat Mülkiyeti: KAT MÜLKİYETİ"));
        assert_eq!(r["fields"].as_array().map(Vec::len), Some(6));
        assert!(metin_uygun(Kalem::Tasinmaz, "İzmir Çeşme Alaçatı mahallesi 123 ada 45 parsel taşınmaza HACİZ konulmasını", &[h.clone()]));
        assert!(!metin_uygun(Kalem::Tasinmaz, "İzmir Çeşme 123 ada 46 parsel taşınmaza HACİZ", &[h]));
        assert_eq!(Kalem::Tasinmaz.talep_turu(&[json!({"talepKodu": 0}), tur.clone()]), Some(tur));
        let s = Hedef { anahtar: "a".into(), ad: "Hastane".into(), kimlik: "SGK Hastane Hak Edişi".into(), maskeli: String::new(), acik: String::new(), ek: Value::Null };
        let r = talep_satiri(Kalem::Sgk, &json!({"talepKodu": 6, "talepMasrafi": 0}), &s);
        assert_eq!((r["kurumAdi"].clone(), r["sorguId"].clone()), (json!("SGK Hastane Hak Edişi"), json!(0)));
        assert!(metin_uygun(Kalem::Sgk, "SGK nezdindeki hak ve alacaklarına HACİZ konulmasını", &[s]));
        assert_eq!((Kalem::coz("tapu"), Kalem::coz("sgk_haciz")), (Some(Kalem::Tasinmaz), Some(Kalem::Sgk)));
    }

    /// Sahte UYAP: taze kimlikle önizleme / gönderim; eski kimlikte EGM yenilenir; hak yoksa gönderilmez.
    #[test]
    fn arac_gonderim_akisi() {
        use crate::icra_guncelle::{Kapsam, Mod, SahteUyap};
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let borclu = BizimBorclu { bag: 1, ad: "ÖRNEK A.Ş.".into(), kimlikler: vec!["1234567890".into()] };
        let calis = |taze: bool, hak: i64, onizleme: bool| {
            let sayac = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(hak));
            let s2 = sayac.clone();
            let u = SahteUyap::yeni(Box::new(move |uc: &str, _g: &Value| {
                Ok(Some(match uc {
                    BORCLU_LISTESI => json!([{"kisiKurumId": 501, "kurumDVO": {"vergiNo": "1234567890", "kurumAdi": "ÖRNEK A.Ş."}}]),
                    TALEP_LISTESI => json!([{"grupKodu": 0, "talepKodu": 4, "talepAdi": "Banka Haczi Talebi"}, tur()]),
                    BAKIYE => json!({"sorguKalanIslemSayisi": s2.load(std::sync::atomic::Ordering::SeqCst)}),
                    EGM => {
                        s2.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        json!({"sorguSonucDVO": {"aracBilgileri": {"aracSayisi": 1, "aracList": [{"plaka": "35KE***1", "marka": "FORD", "model": 2015, "plakaSifreli": "YENI"}]}}})
                    }
                    TALEP_HAZIRLA => json!("<template><content><![CDATA[1-35KE8431 plakalı araca HACİZ konulmasını talep ederim.]]></content></template>"),
                    TALEP_GONDER => json!({"type": "success", "message": "Talebiniz gönderildi."}),
                    _ => Value::Null,
                }))
            }));
            let t = Tarama::new(Mod::Dosya, Kapsam::default());
            let mut uid = "U1".to_string();
            let r = rt.block_on(gonder(&t, &u, 1, &mut uid, "2026/984", Kalem::Arac, &borclu, vec![hedef()], taze, onizleme)).unwrap();
            let c = u.cagrilar.lock().unwrap().clone();
            (r, c)
        };
        let adlar = |c: &[(String, Value)]| c.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
        let (r, c) = calis(true, 5, true);
        assert!(matches!(&r.sonuc, Sonuc::Engel(m) if m.starts_with("önizleme")), "{r:?}");
        assert_eq!(adlar(&c), vec![BORCLU_LISTESI, TALEP_LISTESI, TALEP_HAZIRLA]);
        let (r, c) = calis(true, 5, false);
        assert!(matches!(r.sonuc, Sonuc::Gonderildi(_)), "{r:?}");
        let g = &c.iter().find(|x| x.0 == TALEP_GONDER).unwrap().1;
        let tb: Value = serde_json::from_str(g["talepBilgileri"].as_str().unwrap()).unwrap();
        assert_eq!(tb[0]["plaka"], json!("SIFRE1"));
        let (r, c) = calis(false, 5, false);
        assert!(matches!(r.sonuc, Sonuc::Gonderildi(_)) && r.not.contains("5→4"), "{r:?}");
        let g = &c.iter().find(|x| x.0 == TALEP_GONDER).unwrap().1;
        let tb: Value = serde_json::from_str(g["talepBilgileri"].as_str().unwrap()).unwrap();
        assert_eq!(tb[0]["plaka"], json!("YENI"));
        let (r, c) = calis(false, 0, false);
        assert!(matches!(&r.sonuc, Sonuc::Engel(m) if m.contains("sorgu hakkı yok")), "{r:?}");
        assert!(!adlar(&c).iter().any(|x| x == EGM || x == TALEP_HAZIRLA));
    }
}
